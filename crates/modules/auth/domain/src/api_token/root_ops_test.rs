use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::id::ApiTokenId;
use super::root::ApiTokenRoot;
use super::root_ops::{API_TOKEN_PREFIX, MintInput, assemble_token, display_prefix, mint, touch};

const ID: ApiTokenId = ApiTokenId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const USER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn minted(expires_at: Option<OffsetDateTime>) -> ApiTokenRoot {
    mint(MintInput {
        id: ID,
        user_id: USER,
        token_hash: "hash".to_owned(),
        prefix: "pat_abcd1234".to_owned(),
        label: "ci".to_owned(),
        now: NOW,
        expires_at,
    })
}

#[test]
fn mint_populates_required_fields_and_starts_unrevoked() {
    let expires_at = NOW + Duration::days(90);
    let token = minted(Some(expires_at));

    assert_eq!(
        token,
        ApiTokenRoot {
            id: ID,
            user_id: USER,
            token_hash: "hash".to_owned(),
            prefix: "pat_abcd1234".to_owned(),
            label: "ci".to_owned(),
            expires_at: Some(expires_at),
            revoked_at: None,
            created_at: NOW,
            last_used_at: NOW,
        }
    );
}

#[test]
fn touch_advances_last_used_at_but_never_extends_expires_at() {
    let expires_at = NOW + Duration::days(90);
    let seed = minted(Some(expires_at));
    let later = NOW + Duration::days(1);

    let touched = touch(&seed, later);

    assert_eq!(touched.last_used_at, later);
    assert_eq!(touched.expires_at, Some(expires_at));
    assert_eq!(
        (touched.id, touched.created_at, touched.token_hash),
        (seed.id, seed.created_at, seed.token_hash)
    );
}

#[test]
fn assembles_the_wire_format_pat_public_id_secret() {
    assert_eq!(
        assemble_token("abcd1234", "secret"),
        format!("{API_TOKEN_PREFIX}_abcd1234_secret")
    );
}

#[test]
fn derives_a_non_secret_display_prefix_that_omits_the_secret() {
    let token = assemble_token("abcd1234", "supersecretvalue");
    let prefix = display_prefix("abcd1234");

    assert_eq!(prefix, "pat_abcd1234");
    assert!(!prefix.contains("supersecretvalue"));
    assert!(token.starts_with(&prefix));
}

fn instant() -> impl Strategy<Value = OffsetDateTime> {
    (0i64..4_000_000_000).prop_map(|seconds| OffsetDateTime::from_unix_timestamp(seconds).unwrap())
}

fn token() -> impl Strategy<Value = ApiTokenRoot> {
    (
        any::<u128>(),
        any::<u128>(),
        "[a-f0-9]{64}",
        "[a-z0-9]{8}",
        "[a-z ]{1,40}",
        instant(),
        proptest::option::of(instant()),
    )
        .prop_map(
            |(id, user, token_hash, public_id, label, now, expires_at)| {
                mint(MintInput {
                    id: ApiTokenId::new(Uuid::from_u128(id)),
                    user_id: UserId::new(Uuid::from_u128(user)),
                    token_hash,
                    prefix: display_prefix(&public_id),
                    label,
                    now,
                    expires_at,
                })
            },
        )
}

proptest! {
    #[test]
    fn a_minted_token_carries_its_inputs_starts_unrevoked_and_unused_since_now(
        id in any::<u128>(),
        user in any::<u128>(),
        token_hash in "[a-f0-9]{64}",
        prefix in "pat_[a-z0-9]{8}",
        label in "[a-z ]{1,40}",
        now in instant(),
        expires_at in proptest::option::of(instant()),
    ) {
        let (token_id, user_id) =
            (ApiTokenId::new(Uuid::from_u128(id)), UserId::new(Uuid::from_u128(user)));
        let token = mint(MintInput {
            id: token_id,
            user_id,
            token_hash: token_hash.clone(),
            prefix: prefix.clone(),
            label: label.clone(),
            now,
            expires_at,
        });

        prop_assert_eq!(
            token,
            ApiTokenRoot {
                id: token_id,
                user_id,
                token_hash,
                prefix,
                label,
                expires_at,
                revoked_at: None,
                created_at: now,
                last_used_at: now,
            }
        );
    }

    #[test]
    fn touching_a_token_moves_only_its_last_use_and_never_slides_its_expiry(
        token in token(),
        revoked_at in proptest::option::of(instant()),
        now in instant(),
    ) {
        let token = ApiTokenRoot { revoked_at, ..token };

        prop_assert_eq!(touch(&token, now), ApiTokenRoot { last_used_at: now, ..token });
    }

    #[test]
    fn an_assembled_token_is_its_display_prefix_then_the_secret(
        public_id in "[a-zA-Z0-9]{1,16}",
        secret in "[a-zA-Z0-9]{1,43}",
    ) {
        let token = assemble_token(&public_id, &secret);
        let segments: Vec<&str> = token.splitn(3, '_').collect();

        prop_assert_eq!(&token, &format!("{}_{secret}", display_prefix(&public_id)));
        prop_assert_eq!(segments, vec![API_TOKEN_PREFIX, &public_id, &secret]);
    }
}
