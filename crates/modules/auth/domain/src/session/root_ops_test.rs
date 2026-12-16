use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::id::SessionId;
use super::root::SessionRoot;
use super::root_ops::{CreateInput, create, touch};

const ID: SessionId = SessionId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const USER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn session(subject: &str) -> SessionRoot {
    create(CreateInput {
        id: ID,
        user_id: USER,
        subject: subject.to_owned(),
        now: NOW,
        ttl_seconds: 3600,
        absolute_ttl_seconds: 43200,
    })
}

#[test]
fn create_populates_required_fields_and_starts_unrevoked() {
    let session = session("identity-sub-1");

    assert_eq!(
        (session.id, session.user_id, session.subject.as_str()),
        (ID, USER, "identity-sub-1")
    );
    assert_eq!(session.revoked_at, None);
    assert_eq!((session.created_at, session.last_used_at), (NOW, NOW));
}

#[test]
fn create_computes_expires_at_as_now_plus_ttl_seconds() {
    assert_eq!(session("s").expires_at, NOW + Duration::seconds(3600));
}

#[test]
fn create_computes_absolute_expires_at_as_now_plus_absolute_ttl_seconds_and_is_later_than_expires_at()
 {
    let session = session("s");

    assert_eq!(session.absolute_expires_at, NOW + Duration::seconds(43200));
    assert!(session.expires_at < session.absolute_expires_at);
}

#[test]
fn touch_advances_expires_at_to_now_plus_ttl_seconds_and_updates_last_used_at() {
    let later = NOW + Duration::seconds(1800);

    let touched = touch(&session("s"), later, 3600);

    assert_eq!(touched.expires_at, later + Duration::seconds(3600));
    assert_eq!(touched.last_used_at, later);
}

#[test]
fn touch_clamps_expires_at_to_absolute_expires_at_when_the_new_window_would_exceed_the_cap() {
    let seed = session("s");
    let near_cap = NOW + Duration::seconds(43000);

    let touched = touch(&seed, near_cap, 3600);

    assert_eq!(touched.expires_at, seed.absolute_expires_at);
    assert_eq!(touched.last_used_at, near_cap);
}

#[test]
fn touch_preserves_identity_ownership_subject_created_at_absolute_expires_at_revoked_at() {
    let seed = session("s");

    let touched = touch(&seed, NOW + Duration::seconds(60), 3600);

    assert_eq!(
        SessionRoot {
            expires_at: seed.expires_at,
            last_used_at: seed.last_used_at,
            ..touched
        },
        seed
    );
}

fn instant() -> impl Strategy<Value = OffsetDateTime> {
    (0i64..4_000_000_000).prop_map(|seconds| OffsetDateTime::from_unix_timestamp(seconds).unwrap())
}

fn live_session() -> impl Strategy<Value = SessionRoot> {
    (
        any::<u128>(),
        any::<u128>(),
        "[a-z0-9-]{1,30}",
        instant(),
        1i64..100_000,
    )
        .prop_flat_map(|(id, user, subject, now, ttl_seconds)| {
            (ttl_seconds..200_000).prop_map(move |absolute_ttl_seconds| {
                create(CreateInput {
                    id: SessionId::new(Uuid::from_u128(id)),
                    user_id: UserId::new(Uuid::from_u128(user)),
                    subject: subject.clone(),
                    now,
                    ttl_seconds,
                    absolute_ttl_seconds,
                })
            })
        })
}

proptest! {
    #[test]
    fn a_created_session_carries_its_inputs_and_expires_its_ttls_after_now(
        id in any::<u128>(),
        user in any::<u128>(),
        subject in "[a-z0-9-]{1,30}",
        now in instant(),
        ttl_seconds in 1i64..100_000,
        absolute_ttl_seconds in 1i64..200_000,
    ) {
        let (session_id, user_id) =
            (SessionId::new(Uuid::from_u128(id)), UserId::new(Uuid::from_u128(user)));
        let session = create(CreateInput {
            id: session_id,
            user_id,
            subject: subject.clone(),
            now,
            ttl_seconds,
            absolute_ttl_seconds,
        });

        prop_assert_eq!(
            session,
            SessionRoot {
                id: session_id,
                user_id,
                subject,
                expires_at: now + Duration::seconds(ttl_seconds),
                absolute_expires_at: now + Duration::seconds(absolute_ttl_seconds),
                revoked_at: None,
                created_at: now,
                last_used_at: now,
            }
        );
    }

    #[test]
    fn touching_slides_the_expiry_to_now_plus_ttl_clamped_to_the_absolute_cap(
        session in live_session(),
        now in instant(),
        ttl_seconds in 0i64..300_000,
    ) {
        let candidate = now + Duration::seconds(ttl_seconds);

        prop_assert_eq!(
            touch(&session, now, ttl_seconds),
            SessionRoot {
                expires_at: candidate.min(session.absolute_expires_at),
                last_used_at: now,
                ..session
            }
        );
    }

    #[test]
    fn no_sequence_of_touches_ever_pushes_the_expiry_past_the_absolute_cap(
        session in live_session(),
        touches in proptest::collection::vec((instant(), 0i64..300_000), 0..20),
    ) {
        let cap = session.absolute_expires_at;
        let mut current = session;
        for (now, ttl_seconds) in touches {
            current = touch(&current, now, ttl_seconds);
            prop_assert!(current.expires_at <= cap);
            prop_assert_eq!(current.absolute_expires_at, cap);
        }
    }
}
