use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::errors::UserCodeEntropyExhausted;
use super::id::DeviceGrantId;
use super::root::{DeviceGrantRoot, DeviceGrantStatus};
use super::root_ops::{StartInput, USER_CODE_ALPHABET, approve, start, to_user_code};

const ID: DeviceGrantId =
    DeviceGrantId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const USER: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn started() -> DeviceGrantRoot {
    start(StartInput {
        id: ID,
        device_code_hash: "hash".to_owned(),
        user_code: "ABCD-2345".to_owned(),
        now: NOW,
        ttl_seconds: 600,
    })
}

fn is_user_code(code: &str) -> bool {
    let (head, tail) = code.split_once('-').unwrap_or_default();
    let valid =
        |part: &str| part.len() == 4 && part.chars().all(|ch| USER_CODE_ALPHABET.contains(ch));
    valid(head) && valid(tail)
}

#[test]
fn start_creates_a_pending_unapproved_grant_with_a_ttld_expiry() {
    let grant = started();

    assert_eq!(grant.status, DeviceGrantStatus::Pending);
    assert_eq!((grant.user_id, grant.approved_at), (None, None));
    assert_eq!(grant.created_at, NOW);
    assert_eq!(grant.expires_at, NOW + Duration::seconds(600));
}

#[test]
fn approve_binds_the_grant_to_the_approving_user_and_stamps_approved_at() {
    let later = NOW + Duration::seconds(30);

    let approved = approve(&started(), USER, later);

    assert_eq!(approved.status, DeviceGrantStatus::Approved);
    assert_eq!(approved.user_id, Some(USER));
    assert_eq!(approved.approved_at, Some(later));
    assert_eq!(
        (approved.id, approved.expires_at),
        (ID, started().expires_at)
    );
}

#[test]
fn to_user_code_formats_8_chars_as_xxxx_xxxx_from_the_confusable_free_alphabet() {
    assert_eq!(
        to_user_code(&[0, 1, 2, 3, 4, 5, 6, 7]),
        Ok("ABCD-EFGH".to_owned())
    );
}

#[test]
fn to_user_code_maps_every_byte_into_the_alphabet_modulo_and_omits_0_o_1_i() {
    let code = to_user_code(&[255, 254, 253, 252, 251, 250, 249, 248]).unwrap();

    assert!(is_user_code(&code));
    assert!(!code.contains(['O', '0', '1', 'I']));
}

#[test]
fn to_user_code_consumes_the_first_8_usable_bytes_the_32_char_alphabet_divides_256_so_none_are_rejected()
 {
    assert_eq!(
        to_user_code(&[0, 1, 2, 3, 4, 5, 6, 7, 99, 99]),
        Ok("ABCD-EFGH".to_owned())
    );
}

#[test]
fn to_user_code_fails_when_there_are_too_few_bytes_to_build_8_characters() {
    assert_eq!(to_user_code(&[0, 1, 2]), Err(UserCodeEntropyExhausted {}));
}

fn instant() -> impl Strategy<Value = OffsetDateTime> {
    (0i64..4_000_000_000).prop_map(|seconds| OffsetDateTime::from_unix_timestamp(seconds).unwrap())
}

fn grant() -> impl Strategy<Value = DeviceGrantRoot> {
    (
        any::<u128>(),
        "[a-f0-9]{64}",
        "[A-Z2-9]{4}-[A-Z2-9]{4}",
        instant(),
        1i64..1_000_000,
    )
        .prop_map(|(id, device_code_hash, user_code, now, ttl_seconds)| {
            start(StartInput {
                id: DeviceGrantId::new(Uuid::from_u128(id)),
                device_code_hash,
                user_code,
                now,
                ttl_seconds,
            })
        })
}

proptest! {
    #[test]
    fn a_started_grant_is_pending_unbound_and_expires_its_ttl_after_now(
        id in any::<u128>(),
        device_code_hash in "[a-f0-9]{64}",
        user_code in "[A-Z2-9]{4}-[A-Z2-9]{4}",
        now in instant(),
        ttl_seconds in 1i64..1_000_000,
    ) {
        let grant_id = DeviceGrantId::new(Uuid::from_u128(id));
        let grant = start(StartInput {
            id: grant_id,
            device_code_hash: device_code_hash.clone(),
            user_code: user_code.clone(),
            now,
            ttl_seconds,
        });

        prop_assert_eq!(
            grant,
            DeviceGrantRoot {
                id: grant_id,
                device_code_hash,
                user_code,
                status: DeviceGrantStatus::Pending,
                user_id: None,
                created_at: now,
                expires_at: now + Duration::seconds(ttl_seconds),
                approved_at: None,
            }
        );
    }

    #[test]
    fn approving_binds_the_approver_and_never_touches_the_codes_or_the_expiry(
        grant in grant(),
        user in any::<u128>(),
        now in instant(),
    ) {
        let user_id = UserId::new(Uuid::from_u128(user));

        prop_assert_eq!(
            approve(&grant, user_id, now),
            DeviceGrantRoot {
                status: DeviceGrantStatus::Approved,
                user_id: Some(user_id),
                approved_at: Some(now),
                ..grant
            }
        );
    }

    #[test]
    fn a_user_code_exists_exactly_when_there_are_at_least_eight_bytes(
        bytes in proptest::collection::vec(any::<u8>(), 0..32),
    ) {
        let code = to_user_code(&bytes);

        if bytes.len() >= 8 {
            prop_assert!(code.as_deref().is_ok_and(is_user_code));
        } else {
            prop_assert_eq!(code, Err(UserCodeEntropyExhausted {}));
        }
    }

    #[test]
    fn a_user_code_depends_only_on_the_first_eight_bytes(
        head in proptest::collection::vec(any::<u8>(), 8),
        tail in proptest::collection::vec(any::<u8>(), 0..16),
    ) {
        let extended: Vec<u8> = head.iter().chain(&tail).copied().collect();

        prop_assert_eq!(to_user_code(&extended), to_user_code(&head));
    }

    #[test]
    fn each_user_code_character_is_its_byte_modulo_the_alphabet(
        bytes in proptest::collection::vec(any::<u8>(), 8),
    ) {
        let alphabet: Vec<char> = USER_CODE_ALPHABET.chars().collect();
        let expected: String = bytes
            .iter()
            .map(|&byte| alphabet[usize::from(byte) % alphabet.len()])
            .collect();

        let code = to_user_code(&bytes).unwrap();

        prop_assert_eq!(code.replace('-', ""), expected);
    }
}
