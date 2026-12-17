#![forbid(unsafe_code)]
//! The server as one native process (ADR-0045): the application is built once and served by
//! axum, while the same process consumes the domain-event queue and runs the crons the Worker
//! gets from Cloudflare. Everything stops on one shutdown signal, then background work drains.

mod in_process_http_client;
mod scheduler;

use std::sync::Arc;
use std::time::Duration;

use app::{
    Application, ApplicationAdapters, ApplicationEnvironment, AssemblyError, Authentication,
};
use axum::Router;
use axum::routing::get;
use database::Database;
use platform_infra::config::Config;
use platform_infra::cqrs_runtime::EventQueue;
use platform_infra::email::{MailerReach, MailerSelectionError, mailer_live};
use platform_infra::events::{
    PostgresDomainEventQueueLive, QUEUE_BATCH_SIZE, QueueConsumer, QueuePass,
    consume_postgres_queue,
};
use platform_infra::runtime::HttpClient;
use tokio::net::TcpListener;
use tokio::sync::watch;

pub use in_process_http_client::{InProcessHttpClient, in_process_http_client};
pub use scheduler::every;

pub const OUTBOX_STALE_AFTER: Duration = Duration::from_secs(60);

/// How often the background work runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    pub outbox_sweep: Duration,
    pub session_purge: Duration,
    /// How long the consumer waits after a pass that left the queue empty.
    pub queue_idle_poll: Duration,
}

impl Schedule {
    /// The Worker's crons, on the same periods.
    pub const WORKER: Self = Self {
        outbox_sweep: Duration::from_secs(60),
        session_purge: Duration::from_secs(60 * 60),
        queue_idle_poll: Duration::from_secs(1),
    };
}

#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error(transparent)]
    Mailer(#[from] MailerSelectionError),
    #[error(transparent)]
    Assembly(#[from] AssemblyError),
    #[error("serving HTTP: {0}")]
    Serve(#[from] std::io::Error),
    #[error("connecting to the database: {0}")]
    Database(String),
    #[error(transparent)]
    Http(#[from] platform_infra::runtime::HttpClientError),
}

pub struct NativeHost {
    pub application: Application,
    pub router: Router,
}

/// The application over a long-lived pool, with relayed events going to `platform.event_queue`
/// and both the identity issuer and Stripe reached over `http`.
pub fn compose(
    config: Config,
    database: Database,
    http: Arc<dyn HttpClient>,
) -> Result<NativeHost, HostError> {
    let queue = EventQueue::External(Arc::new(PostgresDomainEventQueueLive::new(
        database.clone(),
    )));
    compose_with_queue(config, database, http, queue)
}

/// The application for one client process (ADR-0047): relayed events are delivered in this
/// process, since no consumer drains `platform.event_queue` for it.
pub fn compose_in_process(
    config: Config,
    database: Database,
    http: Arc<dyn HttpClient>,
) -> Result<NativeHost, HostError> {
    compose_with_queue(config, database, http, EventQueue::InProcess)
}

fn compose_with_queue(
    config: Config,
    database: Database,
    http: Arc<dyn HttpClient>,
    queue: EventQueue,
) -> Result<NativeHost, HostError> {
    let mailer = mailer_live(
        &config,
        MailerReach {
            http: Arc::clone(&http),
            email_binding: None,
            database: database.clone(),
        },
    )?;
    let adapters = ApplicationAdapters::live(&config, Arc::clone(&http), http);
    let mut environment =
        ApplicationEnvironment::new(database, config, Authentication::Live, adapters);
    environment.mailer = mailer;
    environment.queue = queue;
    let application = app::build_application(environment)?;
    let router = application
        .router
        .clone()
        .route("/healthz", get(|| async { "ok" }));
    Ok(NativeHost {
        application,
        router,
    })
}

/// One pass of the domain-event consumer.
pub async fn consume_queue_once(application: &Application) -> QueuePass {
    let runtime = &application.runtime;
    let ledger = runtime.delivery_ledger();
    let pass = consume_postgres_queue(QueueConsumer {
        database: runtime.database(),
        bus: runtime.event_bus(),
        unit_of_work: runtime.unit_of_work(),
        ledger: ledger.as_ref(),
        failures: runtime.unhandled_failures().as_ref(),
    })
    .await;
    pass.unwrap_or_else(|defect| {
        tracing::error!(%defect, "[domain-events] consuming the queue failed");
        QueuePass::default()
    })
}

/// Consumes until shutdown: straight on while passes come back full, otherwise after a pause.
async fn consume_queue(
    application: &Application,
    idle_poll: Duration,
    mut shutdown: watch::Receiver<bool>,
) {
    loop {
        let pass = consume_queue_once(application).await;
        let full = i64::try_from(pass.claimed).is_ok_and(|claimed| claimed >= QUEUE_BATCH_SIZE);
        if full && !*shutdown.borrow() {
            continue;
        }
        tokio::select! {
            () = tokio::time::sleep(idle_poll) => {}
            _ = shutdown.wait_for(|stopping| *stopping) => return,
        }
    }
}

async fn sweep_outbox(application: &Application) {
    match application.runtime.sweep_outbox(OUTBOX_STALE_AFTER).await {
        Ok(swept) => tracing::info!(swept, "[outbox] swept"),
        Err(defect) => tracing::error!(%defect, "[outbox] sweep failed"),
    }
}

async fn purge_expired_sessions(application: &Application) {
    if let Err(error) = jobs::purge_expired_sessions(application.runtime.database()).await {
        tracing::error!(%error, "[sessions] purge failed");
    }
}

/// Serves until `shutdown` turns true, then stops taking requests, stops the consumer and the
/// crons, and waits for background work before returning.
pub async fn serve(
    listener: TcpListener,
    host: NativeHost,
    schedule: Schedule,
    shutdown: watch::Receiver<bool>,
) -> Result<(), HostError> {
    let NativeHost {
        application,
        router,
    } = host;
    let mut stopping = shutdown.clone();
    let server = axum::serve(listener, router).with_graceful_shutdown(async move {
        stopping
            .wait_for(|stopping| *stopping)
            .await
            .map(|_| ())
            .unwrap_or_default();
    });
    let (served, (), (), ()) = tokio::join!(
        server.into_future(),
        consume_queue(&application, schedule.queue_idle_poll, shutdown.clone()),
        every(schedule.outbox_sweep, shutdown.clone(), || sweep_outbox(
            &application
        )),
        every(schedule.session_purge, shutdown, || purge_expired_sessions(
            &application
        )),
    );
    application.execution_context.drain().await;
    served?;
    Ok(())
}

#[cfg(test)]
mod in_process_http_client_integration_test;
#[cfg(test)]
mod in_process_http_client_test;
#[cfg(test)]
mod lib_integration_test;
#[cfg(test)]
mod scheduler_test;
