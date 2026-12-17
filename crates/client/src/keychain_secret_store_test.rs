use std::sync::Arc;

use keyring_core::{CredentialStore, Error, mock};
use pretty_assertions::assert_eq;

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::{
    CredentialError, KeychainSecretStore, LazySecretStore, SecretStore, UnavailableSecretStore,
};

fn mock_store() -> Arc<CredentialStore> {
    mock::Store::new().unwrap()
}

/// The next call on the store's entry fails with `error`.
fn fail_next(store: &Arc<CredentialStore>, error: Error) {
    let entry = store.build("org-cli", "api-token", None).unwrap();
    let cred: &mock::Cred = entry.as_any().downcast_ref().unwrap();
    cred.set_error(error);
}

#[test]
fn reads_nothing_before_a_token_is_written() {
    let secrets = KeychainSecretStore::over(mock_store());

    assert_eq!(secrets.read(), Ok(None));
}

#[test]
fn writes_reads_and_clears_the_token() {
    let secrets = KeychainSecretStore::over(mock_store());

    secrets.write("pat_secret").unwrap();
    let written = secrets.read();
    secrets.clear().unwrap();

    assert_eq!(
        (written, secrets.read()),
        (Ok(Some("pat_secret".to_owned())), Ok(None))
    );
}

#[test]
fn clearing_an_absent_token_succeeds() {
    let secrets = KeychainSecretStore::over(mock_store());

    assert_eq!(secrets.clear(), Ok(()));
}

#[test]
fn a_locked_keychain_is_unavailable_and_another_failure_is_a_refusal() {
    let store = mock_store();
    let secrets = KeychainSecretStore::over(Arc::clone(&store));
    secrets.write("pat_secret").unwrap();

    fail_next(&store, Error::NoStorageAccess("locked".into()));
    let locked = secrets.read();
    fail_next(
        &store,
        Error::Invalid("user".to_owned(), "too long".to_owned()),
    );
    let refused = secrets.clear();

    assert!(
        matches!(locked, Err(CredentialError::KeychainUnavailable(_))),
        "{locked:?}"
    );
    assert!(
        matches!(refused, Err(CredentialError::Keychain(_))),
        "{refused:?}"
    );
}

#[test]
fn a_refused_write_is_a_keychain_error() {
    let store = mock_store();
    let secrets = KeychainSecretStore::over(Arc::clone(&store));

    fail_next(&store, Error::NoDefaultStore);
    let unavailable = secrets.write("pat_secret");
    fail_next(&store, Error::PlatformFailure("disk full".into()));
    let refused = secrets.write("pat_secret");

    assert!(
        matches!(unavailable, Err(CredentialError::KeychainUnavailable(_))),
        "{unavailable:?}"
    );
    assert!(
        matches!(refused, Err(CredentialError::Keychain(_))),
        "{refused:?}"
    );
}

#[test]
fn an_unavailable_keychain_refuses_every_call_with_its_reason() {
    let reason = CredentialError::KeychainUnavailable("no secret service".to_owned());
    let secrets = UnavailableSecretStore::new(reason.clone());

    assert_eq!(
        (secrets.read(), secrets.write("pat"), secrets.clear()),
        (Err(reason.clone()), Err(reason.clone()), Err(reason))
    );
}

#[test]
fn a_lazy_store_opens_once_on_first_use_and_never_before() {
    let opened = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&opened);
    let lazy = LazySecretStore::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        Arc::new(KeychainSecretStore::over(mock_store()))
    });
    let before = opened.load(Ordering::SeqCst);

    lazy.write("pat_secret").unwrap();
    let read = lazy.read();
    lazy.clear().unwrap();

    assert_eq!(
        (before, read, opened.load(Ordering::SeqCst)),
        (0, Ok(Some("pat_secret".to_owned())), 1)
    );
}
