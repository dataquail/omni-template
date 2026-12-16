use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::id::TodoId;
use super::root::TodoRoot;
use super::root_ops::{CreateInput, UpdateInput, complete, create, update};

const TODO: TodoId = TodoId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2025-01-01 00:00 UTC);
const LATER: OffsetDateTime = datetime!(2025-02-01 00:00 UTC);

fn fresh() -> TodoRoot {
    create(CreateInput {
        id: TODO,
        organization_id: ORG,
        title: "Buy milk".to_owned(),
        now: NOW,
    })
}

#[test]
fn create_constructs_an_incomplete_todo_with_the_given_id_title_org_and_timestamps() {
    assert_eq!(
        fresh(),
        TodoRoot {
            id: TODO,
            organization_id: ORG,
            title: "Buy milk".to_owned(),
            completed: false,
            created_at: NOW,
            updated_at: NOW,
        }
    );
}

#[test]
fn update_replaces_title_completed_and_advances_updated_at_preserving_id_org_created_at() {
    let updated = update(
        &fresh(),
        UpdateInput {
            title: "Buy oat milk".to_owned(),
            completed: true,
            now: LATER,
        },
    );

    assert_eq!(
        updated,
        TodoRoot {
            id: TODO,
            organization_id: ORG,
            title: "Buy oat milk".to_owned(),
            completed: true,
            created_at: NOW,
            updated_at: LATER,
        }
    );
}

#[test]
fn complete_flips_completed_to_true_and_re_stamps_updated_at_without_touching_the_title() {
    let completed = complete(&fresh(), LATER);

    assert_eq!(
        (completed.completed, completed.title, completed.updated_at),
        (true, "Buy milk".to_owned(), LATER)
    );
}

#[test]
fn complete_is_idempotent_completing_an_already_done_todo_just_re_stamps_updated_at() {
    let once = complete(&fresh(), NOW);
    let twice = complete(&once, LATER);

    assert_eq!((twice.completed, twice.updated_at), (true, LATER));
}

#[test]
fn update_and_complete_return_new_instances_without_mutating_the_input() {
    let todo = fresh();
    update(
        &todo,
        UpdateInput {
            title: "changed".to_owned(),
            completed: true,
            now: LATER,
        },
    );
    complete(&todo, LATER);

    assert_eq!(todo, fresh());
}

fn instant() -> impl Strategy<Value = OffsetDateTime> {
    (0i64..4_000_000_000).prop_map(|seconds| OffsetDateTime::from_unix_timestamp(seconds).unwrap())
}

fn todo() -> impl Strategy<Value = TodoRoot> {
    (any::<u128>(), any::<u128>(), "[a-zA-Z ]{1,40}", instant()).prop_map(
        |(id, organization_id, title, now)| {
            create(CreateInput {
                id: TodoId::new(Uuid::from_u128(id)),
                organization_id: OrganizationId::new(Uuid::from_u128(organization_id)),
                title,
                now,
            })
        },
    )
}

proptest! {
    #[test]
    fn a_created_todo_carries_its_inputs_and_starts_incomplete(
        id in any::<u128>(),
        organization_id in any::<u128>(),
        title in "[a-zA-Z ]{1,40}",
        now in instant(),
    ) {
        let todo = create(CreateInput {
            id: TodoId::new(Uuid::from_u128(id)),
            organization_id: OrganizationId::new(Uuid::from_u128(organization_id)),
            title: title.clone(),
            now,
        });

        prop_assert_eq!(
            todo,
            TodoRoot {
                id: TodoId::new(Uuid::from_u128(id)),
                organization_id: OrganizationId::new(Uuid::from_u128(organization_id)),
                title,
                completed: false,
                created_at: now,
                updated_at: now,
            }
        );
    }

    #[test]
    fn an_update_never_changes_identity_ownership_or_creation_time(
        todo in todo(),
        title in "[a-zA-Z ]{1,40}",
        completed in any::<bool>(),
        now in instant(),
    ) {
        let updated = update(&todo, UpdateInput { title: title.clone(), completed, now });

        prop_assert_eq!(
            updated,
            TodoRoot { title, completed, updated_at: now, ..todo }
        );
    }

    #[test]
    fn a_completed_todo_is_always_done_whatever_it_was_before(
        todo in todo(),
        was_completed in any::<bool>(),
        now in instant(),
    ) {
        let before = TodoRoot { completed: was_completed, ..todo };

        prop_assert_eq!(
            complete(&before, now),
            TodoRoot { completed: true, updated_at: now, ..before }
        );
    }

    #[test]
    fn completing_twice_is_the_same_as_completing_once_at_the_later_time(
        todo in todo(),
        first in instant(),
        second in instant(),
    ) {
        prop_assert_eq!(complete(&complete(&todo, first), second), complete(&todo, second));
    }
}
