use kernel::ddd::{InvitationId, OrganizationId, UserId};
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::errors::{
    InvitationAlreadyAccepted, InvitationAlreadyRevoked, InvitationExpired,
    InvitationNotAcceptable, InvitationNotOpen, InvitationRevoked as InvitationRevokedError,
};
use super::events::{InvitationAccepted, InvitationIssued, InvitationReissued, InvitationRevoked};
use super::root::InvitationRoot;
use super::root_ops::{AcceptInput, IssueInput, ReissueInput, accept, issue, reissue, revoke};

const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);
const IN_ONE_DAY: OffsetDateTime = datetime!(2026-01-02 00:00 UTC);
const IN_ONE_WEEK: OffsetDateTime = datetime!(2026-01-08 00:00 UTC);
const NEW_EXPIRY: OffsetDateTime = datetime!(2026-01-15 00:00 UTC);

fn invitation_id() -> InvitationId {
    InvitationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

fn organization_id() -> OrganizationId {
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222))
}

fn user_id() -> UserId {
    UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333))
}

fn inputs() -> IssueInput {
    IssueInput {
        id: invitation_id(),
        organization_id: organization_id(),
        invitee_email: "alice@example.com".to_owned(),
        token: "tok-abc".to_owned(),
        expires_at: IN_ONE_WEEK,
        now: NOW,
    }
}

fn seed() -> InvitationRoot {
    issue(inputs()).invitation
}

fn accept_input(now: OffsetDateTime) -> AcceptInput {
    AcceptInput {
        user_id: user_id(),
        now,
    }
}

fn fresh_token(now: OffsetDateTime) -> ReissueInput {
    ReissueInput {
        token: "tok-fresh".to_owned(),
        expires_at: NEW_EXPIRY,
        now,
    }
}

#[test]
fn issue_constructs_a_pending_invitation_and_emits_invitation_issued() {
    let outcome = issue(inputs());

    assert_eq!(outcome.invitation.id, invitation_id());
    assert_eq!(outcome.invitation.organization_id, organization_id());
    assert_eq!(outcome.invitation.invitee_email, "alice@example.com");
    assert_eq!(outcome.invitation.token, "tok-abc");
    assert_eq!(outcome.invitation.accepted_at, None);
    assert_eq!(outcome.invitation.revoked_at, None);
    assert_eq!(
        outcome.events,
        vec![InvitationIssued {
            invitation_id: invitation_id(),
            organization_id: organization_id(),
            invitee_email: "alice@example.com".to_owned()
        }]
    );
}

#[test]
fn accept_sets_accepted_at_and_emits_invitation_accepted_membership_is_the_domain_services_job() {
    let outcome = accept(&seed(), &accept_input(IN_ONE_DAY)).unwrap();

    assert_eq!(outcome.invitation.accepted_at, Some(IN_ONE_DAY));
    assert_eq!(
        outcome.events,
        vec![InvitationAccepted {
            invitation_id: invitation_id(),
            organization_id: organization_id(),
            user_id: user_id()
        }]
    );
}

#[test]
fn accept_fails_invitation_already_accepted_when_accepted_twice() {
    let first = accept(&seed(), &accept_input(IN_ONE_DAY)).unwrap();

    assert_eq!(
        accept(&first.invitation, &accept_input(IN_ONE_DAY)),
        Err(InvitationNotAcceptable::AlreadyAccepted(
            InvitationAlreadyAccepted {
                invitation_id: invitation_id()
            }
        ))
    );
}

#[test]
fn accept_fails_invitation_revoked_when_the_invitation_was_revoked() {
    let revoked = revoke(&seed(), IN_ONE_DAY).unwrap();

    assert_eq!(
        accept(&revoked.invitation, &accept_input(IN_ONE_DAY)),
        Err(InvitationNotAcceptable::Revoked(InvitationRevokedError {
            invitation_id: invitation_id()
        }))
    );
}

#[test]
fn accept_fails_invitation_expired_when_now_is_past_expires_at() {
    assert_eq!(
        accept(&seed(), &accept_input(datetime!(2026-01-09 00:00 UTC))),
        Err(InvitationNotAcceptable::Expired(InvitationExpired {
            invitation_id: invitation_id()
        }))
    );
}

#[test]
fn revoke_sets_revoked_at_and_emits_invitation_revoked() {
    let outcome = revoke(&seed(), IN_ONE_DAY).unwrap();

    assert_eq!(outcome.invitation.revoked_at, Some(IN_ONE_DAY));
    assert_eq!(
        outcome.events,
        vec![InvitationRevoked {
            invitation_id: invitation_id(),
            organization_id: organization_id()
        }]
    );
}

#[test]
fn revoke_fails_invitation_already_accepted_when_the_invitation_was_accepted() {
    let accepted = accept(&seed(), &accept_input(IN_ONE_DAY)).unwrap();

    assert_eq!(
        revoke(&accepted.invitation, IN_ONE_DAY),
        Err(InvitationNotOpen::AlreadyAccepted(
            InvitationAlreadyAccepted {
                invitation_id: invitation_id()
            }
        ))
    );
}

#[test]
fn revoke_fails_invitation_already_revoked_on_a_second_revoke() {
    let first = revoke(&seed(), IN_ONE_DAY).unwrap();

    assert_eq!(
        revoke(&first.invitation, IN_ONE_DAY),
        Err(InvitationNotOpen::AlreadyRevoked(
            InvitationAlreadyRevoked {
                invitation_id: invitation_id()
            }
        ))
    );
}

#[test]
fn reissue_rotates_the_token_resets_the_expiry_and_emits_invitation_reissued() {
    let outcome = reissue(&seed(), fresh_token(IN_ONE_DAY)).unwrap();

    assert_eq!(outcome.invitation.token, "tok-fresh");
    assert_eq!(outcome.invitation.expires_at, NEW_EXPIRY);
    assert_eq!(outcome.invitation.accepted_at, None);
    assert_eq!(outcome.invitation.revoked_at, None);
    assert_eq!(
        outcome.events,
        vec![InvitationReissued {
            invitation_id: invitation_id(),
            organization_id: organization_id(),
            invitee_email: "alice@example.com".to_owned()
        }]
    );
}

#[test]
fn reissue_re_issues_an_expired_but_open_invitation() {
    assert!(reissue(&seed(), fresh_token(datetime!(2026-02-01 00:00 UTC))).is_ok());
}

#[test]
fn reissue_fails_invitation_already_accepted_when_the_invitation_was_accepted() {
    let accepted = accept(&seed(), &accept_input(IN_ONE_DAY)).unwrap();

    assert_eq!(
        reissue(&accepted.invitation, fresh_token(IN_ONE_DAY)),
        Err(InvitationNotOpen::AlreadyAccepted(
            InvitationAlreadyAccepted {
                invitation_id: invitation_id()
            }
        ))
    );
}

#[test]
fn reissue_fails_invitation_already_revoked_when_the_invitation_was_revoked() {
    let revoked = revoke(&seed(), IN_ONE_DAY).unwrap();

    assert_eq!(
        reissue(&revoked.invitation, fresh_token(IN_ONE_DAY)),
        Err(InvitationNotOpen::AlreadyRevoked(
            InvitationAlreadyRevoked {
                invitation_id: invitation_id()
            }
        ))
    );
}

fn instant() -> impl Strategy<Value = OffsetDateTime> {
    (0i64..4_000_000_000).prop_map(|seconds| OffsetDateTime::from_unix_timestamp(seconds).unwrap())
}

fn open_invitation() -> impl Strategy<Value = InvitationRoot> {
    (
        any::<u128>(),
        any::<u128>(),
        "[a-z]{1,10}@[a-z]{1,10}\\.com",
        "[A-Za-z0-9_-]{8,43}",
        instant(),
        instant(),
    )
        .prop_map(
            |(id, organization_id, invitee_email, token, expires_at, now)| {
                issue(IssueInput {
                    id: InvitationId::new(Uuid::from_u128(id)),
                    organization_id: OrganizationId::new(Uuid::from_u128(organization_id)),
                    invitee_email,
                    token,
                    expires_at,
                    now,
                })
                .invitation
            },
        )
}

fn any_user_id() -> impl Strategy<Value = UserId> {
    any::<u128>().prop_map(|id| UserId::new(Uuid::from_u128(id)))
}

fn accepted(invitation: &InvitationRoot, at: OffsetDateTime) -> InvitationRoot {
    accept(
        &InvitationRoot {
            expires_at: at + time::Duration::SECOND,
            ..invitation.clone()
        },
        &AcceptInput {
            user_id: user_id(),
            now: at,
        },
    )
    .unwrap()
    .invitation
}

fn revoked(invitation: &InvitationRoot, at: OffsetDateTime) -> InvitationRoot {
    revoke(invitation, at).unwrap().invitation
}

proptest! {
    #[test]
    fn an_issued_invitation_is_open_carries_its_inputs_and_announces_itself(
        id in any::<u128>(),
        organization in any::<u128>(),
        invitee_email in "[a-z]{1,10}@[a-z]{1,10}\\.com",
        token in "[A-Za-z0-9_-]{8,43}",
        expires_at in instant(),
        now in instant(),
    ) {
        let (invitation_id, organization_id) = (
            InvitationId::new(Uuid::from_u128(id)),
            OrganizationId::new(Uuid::from_u128(organization)),
        );
        let outcome = issue(IssueInput {
            id: invitation_id,
            organization_id,
            invitee_email: invitee_email.clone(),
            token: token.clone(),
            expires_at,
            now,
        });

        prop_assert_eq!(
            outcome.invitation,
            InvitationRoot {
                id: invitation_id,
                organization_id,
                invitee_email: invitee_email.clone(),
                token,
                expires_at,
                accepted_at: None,
                revoked_at: None,
                created_at: now,
            }
        );
        prop_assert_eq!(
            outcome.events,
            vec![InvitationIssued { invitation_id, organization_id, invitee_email }]
        );
    }

    #[test]
    fn an_open_invitation_accepts_exactly_while_now_is_before_its_expiry(
        invitation in open_invitation(),
        user_id in any_user_id(),
        now in instant(),
    ) {
        let result = accept(&invitation, &AcceptInput { user_id, now });

        if now < invitation.expires_at {
            let outcome = result.unwrap();
            prop_assert_eq!(
                outcome.events,
                vec![InvitationAccepted {
                    invitation_id: invitation.id,
                    organization_id: invitation.organization_id,
                    user_id,
                }]
            );
            prop_assert_eq!(
                outcome.invitation,
                InvitationRoot { accepted_at: Some(now), ..invitation }
            );
        } else {
            prop_assert_eq!(
                result,
                Err(InvitationNotAcceptable::Expired(InvitationExpired {
                    invitation_id: invitation.id,
                }))
            );
        }
    }

    #[test]
    fn an_accepted_invitation_never_accepts_again_at_any_time(
        invitation in open_invitation(),
        accepted_at in instant(),
        now in instant(),
    ) {
        prop_assert_eq!(
            accept(&accepted(&invitation, accepted_at), &AcceptInput { user_id: user_id(), now }),
            Err(InvitationNotAcceptable::AlreadyAccepted(InvitationAlreadyAccepted {
                invitation_id: invitation.id,
            }))
        );
    }

    #[test]
    fn a_revoked_invitation_never_accepts_even_before_its_expiry(
        invitation in open_invitation(),
        revoked_at in instant(),
        now in instant(),
    ) {
        prop_assert_eq!(
            accept(&revoked(&invitation, revoked_at), &AcceptInput { user_id: user_id(), now }),
            Err(InvitationNotAcceptable::Revoked(InvitationRevokedError {
                invitation_id: invitation.id,
            }))
        );
    }

    #[test]
    fn an_open_invitation_revokes_whether_or_not_it_has_expired(
        invitation in open_invitation(),
        now in instant(),
    ) {
        let outcome = revoke(&invitation, now).unwrap();

        prop_assert_eq!(
            outcome.events,
            vec![InvitationRevoked {
                invitation_id: invitation.id,
                organization_id: invitation.organization_id,
            }]
        );
        prop_assert_eq!(outcome.invitation, InvitationRoot { revoked_at: Some(now), ..invitation });
    }

    #[test]
    fn a_closed_invitation_never_revokes_or_reissues(
        invitation in open_invitation(),
        closed_at in instant(),
        now in instant(),
        token in "[A-Za-z0-9_-]{8,43}",
        expires_at in instant(),
    ) {
        let already_accepted = Some(InvitationNotOpen::AlreadyAccepted(
            InvitationAlreadyAccepted { invitation_id: invitation.id },
        ));
        let already_revoked = Some(InvitationNotOpen::AlreadyRevoked(
            InvitationAlreadyRevoked { invitation_id: invitation.id },
        ));
        let reissue_input = || ReissueInput { token: token.clone(), expires_at, now };
        let accepted = accepted(&invitation, closed_at);
        let revoked = revoked(&invitation, closed_at);

        prop_assert_eq!(revoke(&accepted, now).err(), already_accepted.clone());
        prop_assert_eq!(revoke(&revoked, now).err(), already_revoked.clone());
        prop_assert_eq!(reissue(&accepted, reissue_input()).err(), already_accepted);
        prop_assert_eq!(reissue(&revoked, reissue_input()).err(), already_revoked);
    }

    #[test]
    fn reissuing_an_open_invitation_rotates_only_its_token_and_expiry(
        invitation in open_invitation(),
        token in "[A-Za-z0-9_-]{8,43}",
        expires_at in instant(),
        now in instant(),
    ) {
        let outcome = reissue(&invitation, ReissueInput { token: token.clone(), expires_at, now })
            .unwrap();

        prop_assert_eq!(
            outcome.events,
            vec![InvitationReissued {
                invitation_id: invitation.id,
                organization_id: invitation.organization_id,
                invitee_email: invitation.invitee_email.clone(),
            }]
        );
        prop_assert_eq!(outcome.invitation, InvitationRoot { token, expires_at, ..invitation });
    }

    #[test]
    fn a_reissued_invitation_accepts_before_its_new_expiry_however_stale_the_old_one(
        invitation in open_invitation(),
        now in instant(),
        lifetime in 1i64..1_000_000,
    ) {
        let expires_at = now + time::Duration::seconds(lifetime);
        let reissued = reissue(
            &invitation,
            ReissueInput { token: "tok-fresh".to_owned(), expires_at, now },
        )
        .unwrap()
        .invitation;

        let accepting = accept(&reissued, &AcceptInput { user_id: user_id(), now });

        prop_assert!(accepting.is_ok());
    }
}
