use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use cqrs::{
    BroadcastUnhandledFailures, Defect, Envelope, Event, UnhandledFailureKind,
    make_unhandled_failures,
};
use database::Database;
use pretty_assertions::assert_eq;
use serde::{Deserialize, Serialize};
use unit_of_work::testing::{InMemoryDeliveryLedger, PassThroughUnitOfWork};

use crate::events::{
    DomainEventQueue, PostgresDomainEventQueueLive, QUEUE_MAX_RETRIES, QueueConsumer, QueuePass,
    consume_postgres_queue,
};
use crate::test_fixtures::emptied;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "InvitationSent")]
struct InvitationSent {
    email: String,
}

impl Event for InvitationSent {
    const TAG: &'static str = "InvitationSent";
}

struct Harness {
    database: Database,
    queue: PostgresDomainEventQueueLive,
    uow: PassThroughUnitOfWork,
    bus: cqrs::EventBus,
    ledger: InMemoryDeliveryLedger,
    failures: Arc<BroadcastUnhandledFailures>,
    runs: Arc<AtomicUsize>,
}

async fn harness(fails: bool) -> Harness {
    let database = emptied(&["platform.event_queue"]).await;
    let uow = PassThroughUnitOfWork::new();
    let bus = uow.event_bus();
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&runs);
    bus.subscribe_after_commit("send-invitation-email", move |_: InvitationSent| {
        let counted = Arc::clone(&counted);
        async move {
            counted.fetch_add(1, Ordering::SeqCst);
            if fails {
                Err(Defect::msg("mail provider down"))
            } else {
                Ok(())
            }
        }
    })
    .unwrap();
    Harness {
        queue: PostgresDomainEventQueueLive::new(database.clone()),
        database,
        uow,
        bus,
        ledger: InMemoryDeliveryLedger::new(),
        failures: make_unhandled_failures(),
        runs,
    }
}

impl Harness {
    fn envelopes(&self, count: usize) -> Vec<Envelope> {
        let events: Vec<cqrs::AnyEvent> = (0..count)
            .map(|index| {
                InvitationSent {
                    email: format!("{index}@example.com"),
                }
                .into()
            })
            .collect();
        self.bus.envelop(&events).unwrap()
    }

    async fn pass(&self) -> QueuePass {
        consume_postgres_queue(QueueConsumer {
            database: &self.database,
            bus: &self.bus,
            unit_of_work: &self.uow,
            ledger: &self.ledger,
            failures: self.failures.as_ref(),
        })
        .await
        .unwrap()
    }

    async fn rows(&self) -> i64 {
        let (count,): (i64,) = self
            .database
            .row("SELECT count(*) FROM platform.event_queue", &[])
            .await
            .unwrap();
        count
    }

    async fn make_ready(&self, attempts: i32) {
        self.database
            .exec(
                "UPDATE platform.event_queue SET visible_at = now(), attempts = $1",
                &[&attempts],
            )
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn delivers_a_sent_envelope_once_and_deletes_its_row() {
    let harness = harness(false).await;
    let unsent = harness.queue.send(&harness.envelopes(1)).await;

    let pass = harness.pass().await;

    assert_eq!(unsent, Vec::<Envelope>::new());
    assert_eq!(
        pass,
        QueuePass {
            claimed: 1,
            acked: 1,
            ..QueuePass::default()
        }
    );
    assert_eq!(harness.runs.load(Ordering::SeqCst), 1);
    assert_eq!(harness.rows().await, 0);
}

#[tokio::test]
async fn an_envelope_sent_twice_is_one_row() {
    let harness = harness(false).await;
    let envelopes = harness.envelopes(1);

    harness.queue.send(&envelopes).await;
    harness.queue.send(&envelopes).await;

    assert_eq!(harness.rows().await, 1);
}

#[tokio::test]
async fn a_failed_reaction_waits_out_its_delay_before_it_is_offered_again() {
    let harness = harness(true).await;
    harness.queue.send(&harness.envelopes(1)).await;

    let first = harness.pass().await;
    let second = harness.pass().await;

    assert_eq!(
        (first.retried, second.claimed, harness.rows().await),
        (1, 0, 1)
    );
}

#[tokio::test]
async fn a_message_that_has_used_its_retries_is_dead_lettered_reported_and_never_offered_again() {
    let harness = harness(true).await;
    let mut reported = harness.failures.subscribe();
    harness.queue.send(&harness.envelopes(1)).await;
    harness
        .make_ready(i32::try_from(QUEUE_MAX_RETRIES).unwrap())
        .await;

    let dead = harness.pass().await;
    harness.make_ready(0).await;
    let after = harness.pass().await;

    let failure = reported.recv().await.unwrap();
    assert_eq!(
        (dead.dead_lettered, after.claimed, harness.rows().await),
        (1, 0, 1)
    );
    assert_eq!(
        (failure.source.as_str(), failure.kind),
        (
            "send-invitation-email",
            UnhandledFailureKind::AfterCommitHandler
        )
    );
}

#[tokio::test]
async fn the_retry_before_the_last_is_still_a_retry() {
    let harness = harness(true).await;
    harness.queue.send(&harness.envelopes(1)).await;
    harness
        .make_ready(i32::try_from(QUEUE_MAX_RETRIES).unwrap() - 1)
        .await;

    let pass = harness.pass().await;

    assert_eq!((pass.retried, pass.dead_lettered), (1, 0));
}

#[tokio::test]
async fn concurrent_consumers_never_claim_the_same_message() {
    let harness = harness(false).await;
    harness.queue.send(&harness.envelopes(10)).await;

    let (first, second) = tokio::join!(harness.pass(), harness.pass());

    assert_eq!(first.claimed + second.claimed, 10);
    assert_eq!(harness.runs.load(Ordering::SeqCst), 10);
    assert_eq!(harness.rows().await, 0);
}
