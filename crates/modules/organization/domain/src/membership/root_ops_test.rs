use kernel::ddd::{OrganizationId, UserId};
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::events::{MembershipCreated, MembershipRevoked};
use super::root::MembershipRoot;
use super::root_ops::{CreateInput, create, revoke};

const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);

fn user_id() -> UserId {
    UserId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa))
}

fn organization_id() -> OrganizationId {
    OrganizationId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb))
}

fn input() -> CreateInput {
    CreateInput {
        user_id: user_id(),
        organization_id: organization_id(),
        now: NOW,
    }
}

#[test]
fn create_sets_user_id_organization_id_created_at() {
    let membership = create(input()).membership;

    assert_eq!(membership.user_id, user_id());
    assert_eq!(membership.organization_id, organization_id());
    assert_eq!(membership.created_at, NOW);
}

#[test]
fn create_emits_membership_created() {
    assert_eq!(
        create(input()).events,
        vec![MembershipCreated {
            user_id: user_id(),
            organization_id: organization_id()
        }]
    );
}

#[test]
fn revoke_emits_membership_revoked() {
    let membership = create(input()).membership;

    assert_eq!(
        revoke(&membership),
        vec![MembershipRevoked {
            user_id: user_id(),
            organization_id: organization_id()
        }]
    );
}

proptest! {
    #[test]
    fn a_created_membership_carries_its_pair_and_announces_it(
        user in any::<u128>(),
        organization in any::<u128>(),
        seconds in 0i64..4_000_000_000,
    ) {
        let (user_id, organization_id) = (
            UserId::new(Uuid::from_u128(user)),
            OrganizationId::new(Uuid::from_u128(organization)),
        );
        let now = OffsetDateTime::from_unix_timestamp(seconds).unwrap();

        let outcome = create(CreateInput { user_id, organization_id, now });

        prop_assert_eq!(
            outcome.membership,
            MembershipRoot { user_id, organization_id, created_at: now }
        );
        prop_assert_eq!(outcome.events, vec![MembershipCreated { user_id, organization_id }]);
    }

    #[test]
    fn revoking_a_membership_announces_exactly_its_pair(
        user in any::<u128>(),
        organization in any::<u128>(),
        seconds in 0i64..4_000_000_000,
    ) {
        let membership = MembershipRoot {
            user_id: UserId::new(Uuid::from_u128(user)),
            organization_id: OrganizationId::new(Uuid::from_u128(organization)),
            created_at: OffsetDateTime::from_unix_timestamp(seconds).unwrap(),
        };

        prop_assert_eq!(
            revoke(&membership),
            vec![MembershipRevoked {
                user_id: membership.user_id,
                organization_id: membership.organization_id,
            }]
        );
    }
}
