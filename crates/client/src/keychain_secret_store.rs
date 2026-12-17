use std::sync::{Arc, OnceLock};

use keyring_core::{CredentialStore, Entry, Error};

use crate::credentials::{CredentialError, SecretStore};

const SERVICE: &str = "org-cli";
const ACCOUNT: &str = "api-token";

/// The token in a keyring credential store: the OS keychain in the binaries, keyring-core's
/// in-memory mock under test.
pub struct KeychainSecretStore {
    store: Arc<CredentialStore>,
}

impl KeychainSecretStore {
    /// The platform's keychain (Keychain Services, Windows Credential Manager, Secret Service).
    pub fn platform() -> Result<Self, CredentialError> {
        keyring::Entry::store_status()
            .as_ref()
            .map_err(|error| CredentialError::KeychainUnavailable(error.to_string()))?;
        keyring_core::get_default_store()
            .map(Self::over)
            .ok_or_else(|| {
                CredentialError::KeychainUnavailable("no default credential store".to_owned())
            })
    }

    pub fn over(store: Arc<CredentialStore>) -> Self {
        Self { store }
    }

    fn entry(&self) -> Result<Entry, CredentialError> {
        self.store.build(SERVICE, ACCOUNT, None).map_err(refused)
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "keyring's Error is non-exhaustive; every other variant is a keychain failure"
)]
fn refused(error: Error) -> CredentialError {
    match error {
        Error::NoStorageAccess(_) | Error::NoDefaultStore => {
            CredentialError::KeychainUnavailable(error.to_string())
        }
        other => CredentialError::Keychain(other.to_string()),
    }
}

impl SecretStore for KeychainSecretStore {
    fn read(&self) -> Result<Option<String>, CredentialError> {
        match self.entry()?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(refused(error)),
        }
    }

    fn write(&self, secret: &str) -> Result<(), CredentialError> {
        self.entry()?.set_password(secret).map_err(refused)
    }

    fn clear(&self) -> Result<(), CredentialError> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(refused(error)),
        }
    }
}

/// Stands in when the platform has no keychain (a headless Linux CI runner): every call fails
/// with the reason, while `APP_API_TOKEN` still authenticates.
pub struct UnavailableSecretStore {
    reason: CredentialError,
}

impl UnavailableSecretStore {
    pub fn new(reason: CredentialError) -> Self {
        Self { reason }
    }
}

impl SecretStore for UnavailableSecretStore {
    fn read(&self) -> Result<Option<String>, CredentialError> {
        Err(self.reason.clone())
    }

    fn write(&self, _: &str) -> Result<(), CredentialError> {
        Err(self.reason.clone())
    }

    fn clear(&self) -> Result<(), CredentialError> {
        Err(self.reason.clone())
    }
}

/// Opens its store on first use, so a run that never needs the keychain (a token from
/// `APP_API_TOKEN`, `--help`) never touches it.
pub struct LazySecretStore {
    open: Box<dyn Fn() -> Arc<dyn SecretStore> + Send + Sync>,
    opened: OnceLock<Arc<dyn SecretStore>>,
}

impl LazySecretStore {
    pub fn new(open: impl Fn() -> Arc<dyn SecretStore> + Send + Sync + 'static) -> Self {
        Self {
            open: Box::new(open),
            opened: OnceLock::new(),
        }
    }

    /// The platform keychain, or the reason it is unavailable.
    pub fn platform() -> Self {
        Self::new(|| match KeychainSecretStore::platform() {
            Ok(keychain) => Arc::new(keychain),
            Err(reason) => Arc::new(UnavailableSecretStore::new(reason)),
        })
    }

    fn store(&self) -> &Arc<dyn SecretStore> {
        self.opened.get_or_init(|| (self.open)())
    }
}

impl SecretStore for LazySecretStore {
    fn read(&self) -> Result<Option<String>, CredentialError> {
        self.store().read()
    }

    fn write(&self, secret: &str) -> Result<(), CredentialError> {
        self.store().write(secret)
    }

    fn clear(&self) -> Result<(), CredentialError> {
        self.store().clear()
    }
}
