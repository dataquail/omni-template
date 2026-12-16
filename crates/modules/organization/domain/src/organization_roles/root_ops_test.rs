use kernel::ddd::{OrganizationId, UserId};
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use uuid::Uuid;

use super::errors::{AlreadyHasOrganizationRole, DoesNotHaveOrganizationRole};
use super::events::{OrganizationRoleGranted, OrganizationRoleRevoked};
use super::issued_role_value_object::IssuedRoleValueObject;
use super::organization_role_value_object::OrganizationRoleValueObject::Admin;
use super::root::OrganizationRolesRoot;
use super::root_ops::{empty, grant_role, revoke_role};

fn user_id() -> UserId {
    UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

fn org_id() -> OrganizationId {
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222))
}

fn issued_by() -> UserId {
    UserId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999))
}

#[test]
fn empty_constructs_an_aggregate_with_no_roles() {
    let aggregate = empty(user_id(), org_id());

    assert_eq!(aggregate.user_id, user_id());
    assert_eq!(aggregate.organization_id, org_id());
    assert_eq!(aggregate.roles, vec![]);
}

#[test]
fn grant_role_adds_the_role_and_emits_organization_role_granted_carrying_issued_by() {
    let outcome = grant_role(&empty(user_id(), org_id()), Admin, issued_by()).unwrap();

    assert_eq!(
        outcome.organization_roles.roles,
        vec![IssuedRoleValueObject {
            role: Admin,
            issued_by: issued_by()
        }]
    );
    assert_eq!(
        outcome.events,
        vec![OrganizationRoleGranted {
            user_id: user_id(),
            organization_id: org_id(),
            role: Admin,
            issued_by: issued_by()
        }]
    );
}

#[test]
fn grant_role_fails_already_has_organization_role_when_the_role_is_already_held() {
    let first = grant_role(&empty(user_id(), org_id()), Admin, issued_by()).unwrap();

    assert_eq!(
        grant_role(&first.organization_roles, Admin, issued_by()),
        Err(AlreadyHasOrganizationRole {
            user_id: user_id(),
            organization_id: org_id(),
            role: Admin
        })
    );
}

#[test]
fn revoke_role_removes_the_role_and_emits_organization_role_revoked() {
    let granted = grant_role(&empty(user_id(), org_id()), Admin, issued_by()).unwrap();

    let outcome = revoke_role(&granted.organization_roles, Admin).unwrap();

    assert_eq!(outcome.organization_roles.roles, vec![]);
    assert_eq!(
        outcome.events,
        vec![OrganizationRoleRevoked {
            user_id: user_id(),
            organization_id: org_id(),
            role: Admin
        }]
    );
}

#[test]
fn revoke_role_fails_does_not_have_organization_role_when_the_role_isnt_held() {
    assert_eq!(
        revoke_role(&empty(user_id(), org_id()), Admin),
        Err(DoesNotHaveOrganizationRole {
            user_id: user_id(),
            organization_id: org_id(),
            role: Admin
        })
    );
}

fn any_user_id() -> impl Strategy<Value = UserId> {
    any::<u128>().prop_map(|id| UserId::new(Uuid::from_u128(id)))
}

fn any_org_id() -> impl Strategy<Value = OrganizationId> {
    any::<u128>().prop_map(|id| OrganizationId::new(Uuid::from_u128(id)))
}

proptest! {
    #[test]
    fn an_empty_aggregate_belongs_to_its_user_and_organization_and_holds_nothing(
        user_id in any_user_id(),
        organization_id in any_org_id(),
    ) {
        prop_assert_eq!(
            empty(user_id, organization_id),
            OrganizationRolesRoot { user_id, organization_id, roles: vec![] }
        );
    }

    #[test]
    fn a_granted_role_records_its_issuer_and_revoking_it_restores_the_empty_aggregate(
        user_id in any_user_id(),
        organization_id in any_org_id(),
        issuer in any_user_id(),
    ) {
        let start = empty(user_id, organization_id);
        let granted = grant_role(&start, Admin, issuer).unwrap();
        let revoked = revoke_role(&granted.organization_roles, Admin).unwrap();

        prop_assert_eq!(
            granted.organization_roles.roles,
            vec![IssuedRoleValueObject { role: Admin, issued_by: issuer }]
        );
        prop_assert_eq!(
            granted.events,
            vec![OrganizationRoleGranted {
                user_id,
                organization_id,
                role: Admin,
                issued_by: issuer,
            }]
        );
        prop_assert_eq!(
            revoked.events,
            vec![OrganizationRoleRevoked { user_id, organization_id, role: Admin }]
        );
        prop_assert_eq!(revoked.organization_roles, start);
    }

    #[test]
    fn any_grant_revoke_sequence_succeeds_exactly_when_it_changes_whether_the_role_is_held(
        user_id in any_user_id(),
        organization_id in any_org_id(),
        steps in proptest::collection::vec(proptest::option::of(any_user_id()), 0..20),
    ) {
        let mut aggregate = empty(user_id, organization_id);
        let mut holder: Option<UserId> = None;
        for step in steps {
            match step {
                Some(issuer) => match grant_role(&aggregate, Admin, issuer) {
                    Ok(outcome) => {
                        prop_assert!(holder.is_none());
                        aggregate = outcome.organization_roles;
                        holder = Some(issuer);
                    }
                    Err(error) => {
                        prop_assert!(holder.is_some());
                        prop_assert_eq!(
                            error,
                            AlreadyHasOrganizationRole { user_id, organization_id, role: Admin }
                        );
                    }
                },
                None => match revoke_role(&aggregate, Admin) {
                    Ok(outcome) => {
                        prop_assert!(holder.is_some());
                        aggregate = outcome.organization_roles;
                        holder = None;
                    }
                    Err(error) => {
                        prop_assert!(holder.is_none());
                        prop_assert_eq!(
                            error,
                            DoesNotHaveOrganizationRole { user_id, organization_id, role: Admin }
                        );
                    }
                },
            }
            prop_assert_eq!(
                aggregate.clone(),
                OrganizationRolesRoot {
                    user_id,
                    organization_id,
                    roles: holder
                        .map(|issued_by| IssuedRoleValueObject { role: Admin, issued_by })
                        .into_iter()
                        .collect(),
                }
            );
        }
    }
}
