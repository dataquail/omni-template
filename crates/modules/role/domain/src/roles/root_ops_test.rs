use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use uuid::Uuid;

use super::errors::{AlreadyHasRole, DoesNotHaveRole};
use super::events::{RoleGranted, RoleRevoked};
use super::role_value_object::RoleValueObject::SuperAdmin;
use super::root::RolesRoot;
use super::root_ops;

fn user_id() -> UserId {
    UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

#[test]
fn empty_constructs_an_aggregate_with_no_roles() {
    let aggregate = root_ops::empty(user_id());

    assert_eq!(aggregate.user_id, user_id());
    assert_eq!(aggregate.roles, vec![]);
}

#[test]
fn grant_adds_the_role_and_emits_role_granted() {
    let outcome = root_ops::grant(&root_ops::empty(user_id()), SuperAdmin).unwrap();

    assert_eq!(outcome.roles.roles, vec![SuperAdmin]);
    assert_eq!(
        outcome.events,
        vec![RoleGranted {
            user_id: user_id(),
            role: SuperAdmin
        }]
    );
}

#[test]
fn grant_fails_already_has_role_when_the_role_is_already_held() {
    let first = root_ops::grant(&root_ops::empty(user_id()), SuperAdmin).unwrap();

    assert_eq!(
        root_ops::grant(&first.roles, SuperAdmin),
        Err(AlreadyHasRole {
            user_id: user_id(),
            role: SuperAdmin
        })
    );
}

#[test]
fn revoke_removes_the_role_and_emits_role_revoked() {
    let granted = root_ops::grant(&root_ops::empty(user_id()), SuperAdmin).unwrap();
    let outcome = root_ops::revoke(&granted.roles, SuperAdmin).unwrap();

    assert_eq!(outcome.roles.roles, vec![]);
    assert_eq!(
        outcome.events,
        vec![RoleRevoked {
            user_id: user_id(),
            role: SuperAdmin
        }]
    );
}

#[test]
fn revoke_fails_does_not_have_role_when_the_role_is_not_held() {
    assert_eq!(
        root_ops::revoke(&root_ops::empty(user_id()), SuperAdmin),
        Err(DoesNotHaveRole {
            user_id: user_id(),
            role: SuperAdmin
        })
    );
}

fn any_user_id() -> impl Strategy<Value = UserId> {
    any::<u128>().prop_map(|id| UserId::new(Uuid::from_u128(id)))
}

proptest! {
    #[test]
    fn an_empty_aggregate_belongs_to_its_user_and_holds_nothing(user_id in any_user_id()) {
        prop_assert_eq!(root_ops::empty(user_id), RolesRoot { user_id, roles: vec![] });
    }

    #[test]
    fn granting_then_revoking_returns_to_the_empty_aggregate(user_id in any_user_id()) {
        let empty = root_ops::empty(user_id);
        let granted = root_ops::grant(&empty, SuperAdmin).unwrap();
        let revoked = root_ops::revoke(&granted.roles, SuperAdmin).unwrap();

        prop_assert_eq!(granted.events, vec![RoleGranted { user_id, role: SuperAdmin }]);
        prop_assert_eq!(revoked.events, vec![RoleRevoked { user_id, role: SuperAdmin }]);
        prop_assert_eq!(revoked.roles, empty);
    }

    #[test]
    fn any_grant_revoke_sequence_succeeds_exactly_when_it_changes_whether_the_role_is_held(
        user_id in any_user_id(),
        grants in proptest::collection::vec(any::<bool>(), 0..20),
    ) {
        let mut aggregate = root_ops::empty(user_id);
        let mut held = false;
        for grant in grants {
            if grant {
                match root_ops::grant(&aggregate, SuperAdmin) {
                    Ok(outcome) => {
                        prop_assert!(!held);
                        aggregate = outcome.roles;
                    }
                    Err(error) => {
                        prop_assert!(held);
                        prop_assert_eq!(error, AlreadyHasRole { user_id, role: SuperAdmin });
                    }
                }
                held = true;
            } else {
                match root_ops::revoke(&aggregate, SuperAdmin) {
                    Ok(outcome) => {
                        prop_assert!(held);
                        aggregate = outcome.roles;
                    }
                    Err(error) => {
                        prop_assert!(!held);
                        prop_assert_eq!(error, DoesNotHaveRole { user_id, role: SuperAdmin });
                    }
                }
                held = false;
            }
            prop_assert_eq!(aggregate.user_id, user_id);
            prop_assert_eq!(aggregate.roles.clone(), if held { vec![SuperAdmin] } else { vec![] });
        }
    }
}
