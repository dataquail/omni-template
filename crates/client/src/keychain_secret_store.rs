use std::sync::Arc;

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
