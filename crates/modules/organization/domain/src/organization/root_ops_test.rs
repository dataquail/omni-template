use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::errors::{OrganizationAlreadyDeleted, OrganizationNotDeleted};
use super::events::{OrganizationCreated, OrganizationRestored, OrganizationSoftDeleted};
use super::root::OrganizationRoot;
use super::root_ops::{CreateInput, create, restore, soft_delete};

const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);
const LATER: OffsetDateTime = datetime!(2026-02-01 00:00 UTC);

fn id() -> OrganizationId {
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

fn seed() -> OrganizationRoot {
    create(CreateInput {
        id: id(),
        name: "Acme".to_owned(),
        now: NOW,
    })
    .organization
}

#[test]
fn create_sets_id_name_timestamps_deleted_at_is_none() {
    let organization = seed();

    assert_eq!(organization.id, id());
    assert_eq!(organization.name, "Acme");
    assert_eq!(organization.created_at, NOW);
    assert_eq!(organization.updated_at, NOW);
    assert_eq!(organization.deleted_at, None);
}

#[test]
fn create_emits_organization_created() {
    let outcome = create(CreateInput {
        id: id(),
        name: "Acme".to_owned(),
        now: NOW,
    });

    assert_eq!(
        outcome.events,
        vec![OrganizationCreated {
            organization_id: id(),
            name: "Acme".to_owned()
        }]
    );
}

#[test]
fn soft_delete_sets_deleted_at_and_updated_at_emits_organization_soft_deleted() {
    let outcome = soft_delete(&seed(), LATER).unwrap();

    assert_eq!(outcome.organization.deleted_at, Some(LATER));
    assert_eq!(outcome.organization.updated_at, LATER);
    assert_eq!(
        outcome.events,
        vec![OrganizationSoftDeleted {
            organization_id: id()
        }]
    );
}

#[test]
fn soft_delete_fails_organization_already_deleted_when_the_org_is_already_soft_deleted() {
    let first = soft_delete(&seed(), LATER).unwrap();

    assert_eq!(
        soft_delete(&first.organization, LATER),
        Err(OrganizationAlreadyDeleted {
            organization_id: id()
        })
    );
}

#[test]
fn restore_clears_deleted_at_and_emits_organization_restored() {
    let deleted = soft_delete(&seed(), LATER).unwrap().organization;

    let restored = restore(&deleted, LATER).unwrap();

    assert_eq!(restored.organization.deleted_at, None);
    assert_eq!(
        restored.events,
        vec![OrganizationRestored {
            organization_id: id()
        }]
    );
}

#[test]
fn restore_fails_organization_not_deleted_when_the_org_isnt_deleted() {
    assert_eq!(
        restore(&seed(), LATER),
        Err(OrganizationNotDeleted {
            organization_id: id()
        })
    );
}

fn instant() -> impl Strategy<Value = OffsetDateTime> {
    (0i64..4_000_000_000).prop_map(|seconds| OffsetDateTime::from_unix_timestamp(seconds).unwrap())
}

fn organization() -> impl Strategy<Value = OrganizationRoot> {
    (any::<u128>(), "[a-zA-Z ]{1,40}", instant()).prop_map(|(id, name, now)| {
        create(CreateInput {
            id: OrganizationId::new(Uuid::from_u128(id)),
            name,
            now,
        })
        .organization
    })
}

proptest! {
    #[test]
    fn a_created_organization_is_active_carries_its_inputs_and_announces_itself(
        id in any::<u128>(),
        name in "[a-zA-Z ]{1,40}",
        now in instant(),
    ) {
        let organization_id = OrganizationId::new(Uuid::from_u128(id));
        let outcome = create(CreateInput { id: organization_id, name: name.clone(), now });

        prop_assert_eq!(
            outcome.organization,
            OrganizationRoot {
                id: organization_id,
                name: name.clone(),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            }
        );
        prop_assert_eq!(outcome.events, vec![OrganizationCreated { organization_id, name }]);
    }

    #[test]
    fn soft_deleting_an_active_organization_tombstones_it_at_now(
        organization in organization(),
        now in instant(),
    ) {
        let outcome = soft_delete(&organization, now).unwrap();

        prop_assert_eq!(
            outcome.events,
            vec![OrganizationSoftDeleted { organization_id: organization.id }]
        );
        prop_assert_eq!(
            outcome.organization,
            OrganizationRoot { updated_at: now, deleted_at: Some(now), ..organization }
        );
    }

    #[test]
    fn a_deleted_organization_never_deletes_again(
        organization in organization(),
        deleted_at in instant(),
        now in instant(),
    ) {
        let deleted = soft_delete(&organization, deleted_at).unwrap().organization;

        prop_assert_eq!(
            soft_delete(&deleted, now),
            Err(OrganizationAlreadyDeleted { organization_id: organization.id })
        );
    }

    #[test]
    fn an_active_organization_never_restores(organization in organization(), now in instant()) {
        prop_assert_eq!(
            restore(&organization, now),
            Err(OrganizationNotDeleted { organization_id: organization.id })
        );
    }

    #[test]
    fn restoring_a_deleted_organization_reactivates_it_untouched_but_for_updated_at(
        organization in organization(),
        deleted_at in instant(),
        now in instant(),
    ) {
        let deleted = soft_delete(&organization, deleted_at).unwrap().organization;
        let outcome = restore(&deleted, now).unwrap();

        prop_assert_eq!(
            outcome.events,
            vec![OrganizationRestored { organization_id: organization.id }]
        );
        prop_assert_eq!(
            outcome.organization,
            OrganizationRoot { updated_at: now, ..organization }
        );
    }
}
