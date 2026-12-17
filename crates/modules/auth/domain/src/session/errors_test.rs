use kernel::ddd::PersistenceUnavailable;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::errors::{RevokeSessionError, SessionMissingError, SessionRevoked};
use super::id::SessionId;

#[test]
fn an_unavailable_store_is_a_missing_or_revoke_failure_of_its_own() {
    let unavailable = PersistenceUnavailable::new("down");

    assert_eq!(
        SessionMissingError::from(unavailable.clone()),
        SessionMissingError::PersistenceUnavailable(unavailable.clone())
    );
    assert_eq!(
        RevokeSessionError::from(unavailable.clone()),
        RevokeSessionError::PersistenceUnavailable(unavailable)
    );
}

#[test]
fn revoking_a_revoked_session_says_so() {
    let revoked = SessionRevoked {
        session_id: SessionId::new(Uuid::nil()),
    };

    assert_eq!(
        RevokeSessionError::from(revoked.clone()),
        RevokeSessionError::SessionRevoked(revoked)
    );
}
