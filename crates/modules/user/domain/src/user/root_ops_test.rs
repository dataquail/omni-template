use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::events::{UserAddressUpdated, UserCreated, UserDeleted};
use super::root::UserRoot;
use super::root_ops::{CreateInput, UpdateAddressInput, create, mark_deleted, update_address};
use super::value_objects::address_value_object::AddressValueObject;

const ID: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);
const LATER: OffsetDateTime = datetime!(2025-02-01 0:00 UTC);

fn address() -> AddressValueObject {
    AddressValueObject::new("USA", "123 Main St", "12345").unwrap()
}

fn input(email: &str, address: Option<AddressValueObject>) -> CreateInput {
    CreateInput {
        id: ID,
        email: email.to_owned(),
        address,
        now: NOW,
    }
}

fn seed_user() -> UserRoot {
    create(input("alice@example.com", Some(address()))).user
}

fn canada() -> UpdateAddressInput {
    UpdateAddressInput {
        country: Some("Canada".to_owned()),
        ..UpdateAddressInput::default()
    }
}

#[test]
fn create_sets_id_email_and_address_from_input() {
    let user = seed_user();

    assert_eq!(user.id, ID);
    assert_eq!(user.email, "alice@example.com");
    assert_eq!(user.address, Some(address()));
}

#[test]
fn create_creates_an_address_less_user_when_address_is_none() {
    let outcome = create(input("jit@example.com", None));

    assert_eq!(outcome.user.address, None);
    assert_eq!(outcome.events[0].address, None);
}

#[test]
fn create_sets_created_at_and_updated_at_to_the_provided_time() {
    let user = seed_user();

    assert_eq!((user.created_at, user.updated_at), (NOW, NOW));
}

#[test]
fn create_emits_a_single_user_created_event_with_user_id_email_address() {
    let outcome = create(input("alice@example.com", Some(address())));

    assert_eq!(
        outcome.events,
        vec![UserCreated {
            user_id: ID,
            email: "alice@example.com".to_owned(),
            address: Some(address()),
        }]
    );
}

#[test]
fn mark_deleted_leaves_user_state_unchanged() {
    let original = seed_user();

    assert_eq!(mark_deleted(&original).user, original);
}

#[test]
fn mark_deleted_emits_a_single_user_deleted_event() {
    assert_eq!(
        mark_deleted(&seed_user()).events,
        vec![UserDeleted { user_id: ID }]
    );
}

#[test]
fn update_address_replaces_all_address_fields_when_all_provided() {
    let outcome = update_address(
        &seed_user(),
        UpdateAddressInput {
            country: Some("Canada".to_owned()),
            street: Some("456 Maple Ave".to_owned()),
            postal_code: Some("K1A0B1".to_owned()),
        },
        LATER,
    )
    .unwrap();

    assert_eq!(
        outcome.user.address,
        Some(AddressValueObject::new("Canada", "456 Maple Ave", "K1A0B1").unwrap())
    );
}

#[test]
fn update_address_merges_partial_updates_with_the_existing_address() {
    let outcome = update_address(&seed_user(), canada(), LATER).unwrap();

    assert_eq!(
        outcome.user.address,
        Some(AddressValueObject::new("Canada", "123 Main St", "12345").unwrap())
    );
}

#[test]
fn update_address_updates_updated_at_but_preserves_created_at() {
    let outcome = update_address(&seed_user(), canada(), LATER).unwrap();

    assert_eq!(
        (outcome.user.created_at, outcome.user.updated_at),
        (NOW, LATER)
    );
}

#[test]
fn update_address_emits_user_address_updated_with_the_merged_address_fields() {
    let outcome = update_address(&seed_user(), canada(), LATER).unwrap();

    assert_eq!(
        outcome.events,
        vec![UserAddressUpdated {
            user_id: ID,
            country: "Canada".to_owned(),
            street: "123 Main St".to_owned(),
            postal_code: "12345".to_owned(),
        }]
    );
}

fn instant() -> impl Strategy<Value = OffsetDateTime> {
    (0i64..4_000_000_000).prop_map(|seconds| OffsetDateTime::from_unix_timestamp(seconds).unwrap())
}

fn country() -> impl Strategy<Value = String> {
    "[A-Za-z ]{2,50}"
}

fn street() -> impl Strategy<Value = String> {
    "[A-Za-z0-9 ]{2,50}"
}

fn postal_code() -> impl Strategy<Value = String> {
    "[A-Z0-9]{2,10}"
}

fn valid_address() -> impl Strategy<Value = AddressValueObject> {
    (country(), street(), postal_code()).prop_map(|(country, street, postal_code)| {
        AddressValueObject::new(country, street, postal_code).unwrap()
    })
}

fn user() -> impl Strategy<Value = UserRoot> {
    (
        any::<u128>(),
        "[a-z]{1,10}@[a-z]{1,10}\\.com",
        proptest::option::of(valid_address()),
        instant(),
    )
        .prop_map(|(id, email, address, now)| {
            create(CreateInput {
                id: UserId::new(Uuid::from_u128(id)),
                email,
                address,
                now,
            })
            .user
        })
}

proptest! {
    #[test]
    fn a_created_user_carries_its_inputs_and_announces_them(
        id in any::<u128>(),
        email in "[a-z]{1,10}@[a-z]{1,10}\\.com",
        address in proptest::option::of(valid_address()),
        now in instant(),
    ) {
        let user_id = UserId::new(Uuid::from_u128(id));
        let outcome = create(CreateInput {
            id: user_id,
            email: email.clone(),
            address: address.clone(),
            now,
        });

        prop_assert_eq!(
            outcome.user,
            UserRoot {
                id: user_id,
                email: email.clone(),
                address: address.clone(),
                created_at: now,
                updated_at: now,
            }
        );
        prop_assert_eq!(outcome.events, vec![UserCreated { user_id, email, address }]);
    }

    #[test]
    fn marking_a_user_deleted_announces_it_without_changing_it(user in user()) {
        let outcome = mark_deleted(&user);

        prop_assert_eq!(outcome.events, vec![UserDeleted { user_id: user.id }]);
        prop_assert_eq!(outcome.user, user);
    }

    #[test]
    fn an_address_update_overrides_exactly_the_given_fields_of_the_current_address(
        user in user(),
        current in valid_address(),
        country in proptest::option::of(country()),
        street in proptest::option::of(street()),
        postal_code in proptest::option::of(postal_code()),
        now in instant(),
    ) {
        let user = UserRoot { address: Some(current.clone()), ..user };
        let expected = AddressValueObject::new(
            country.clone().unwrap_or_else(|| current.country().to_owned()),
            street.clone().unwrap_or_else(|| current.street().to_owned()),
            postal_code.clone().unwrap_or_else(|| current.postal_code().to_owned()),
        )
        .unwrap();

        let outcome =
            update_address(&user, UpdateAddressInput { country, street, postal_code }, now)
                .unwrap();

        prop_assert_eq!(
            outcome.events,
            vec![UserAddressUpdated {
                user_id: user.id,
                country: expected.country().to_owned(),
                street: expected.street().to_owned(),
                postal_code: expected.postal_code().to_owned(),
            }]
        );
        prop_assert_eq!(
            outcome.user,
            UserRoot { address: Some(expected), updated_at: now, ..user }
        );
    }

    #[test]
    fn an_address_less_user_takes_an_address_only_when_every_field_is_given(
        user in user(),
        country in proptest::option::of(country()),
        street in proptest::option::of(street()),
        postal_code in proptest::option::of(postal_code()),
        now in instant(),
    ) {
        let user = UserRoot { address: None, ..user };
        let complete = country.is_some() && street.is_some() && postal_code.is_some();

        let input = UpdateAddressInput { country, street, postal_code };
        let result = update_address(&user, input, now);

        prop_assert_eq!(result.is_ok(), complete);
    }

    #[test]
    fn a_field_outside_its_length_bounds_never_updates_the_address(
        user in user(),
        country in prop_oneof!["[A-Za-z]{0,1}", "[A-Za-z]{51,60}"],
        now in instant(),
    ) {
        let input = UpdateAddressInput { country: Some(country), ..UpdateAddressInput::default() };

        let refusal = update_address(&user, input, now).err().map(|error| error.message);

        prop_assert!(refusal.is_some_and(|message| message.starts_with("country: ")));
    }
}
