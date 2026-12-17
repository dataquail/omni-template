use std::sync::Arc;

use contracts::ids::OrganizationId;

use crate::settings_file::{Settings, SettingsFile};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CredentialError {
    #[error("the OS keychain is unavailable ({0}); set APP_API_TOKEN instead")]
    KeychainUnavailable(String),
    #[error("the OS keychain refused the request: {0}")]
    Keychain(String),
    #[error("writing {path}: {reason}")]
    Settings { path: String, reason: String },
    #[error("no configuration directory: set XDG_CONFIG_HOME or HOME")]
    NoConfigDir,
}

/// Where the bearer token is kept between runs.
pub trait SecretStore: Send + Sync {
    fn read(&self) -> Result<Option<String>, CredentialError>;
    fn write(&self, secret: &str) -> Result<(), CredentialError>;
    /// Clearing a secret that is not there succeeds.
    fn clear(&self) -> Result<(), CredentialError>;
}

/// The token and the default organization, as the CLI and the MCP server resolve them.
#[derive(Clone)]
pub struct Credentials {
    secrets: Arc<dyn SecretStore>,
    settings: Option<SettingsFile>,
    env_token: Option<String>,
}

impl Credentials {
    pub fn new(
        secrets: Arc<dyn SecretStore>,
        settings: Option<SettingsFile>,
        env_token: Option<String>,
    ) -> Self {
        Self {
            secrets,
            settings,
            env_token,
        }
    }

    /// `APP_API_TOKEN` when set, else the stored token.
    pub fn token(&self) -> Result<Option<String>, CredentialError> {
        match &self.env_token {
            Some(token) => Ok(Some(token.clone())),
            None => self.secrets.read(),
        }
    }

    pub fn save_token(&self, token: &str) -> Result<(), CredentialError> {
        self.secrets.write(token)
    }

    pub fn clear_token(&self) -> Result<(), CredentialError> {
        self.secrets.clear()
    }

    pub fn default_org(&self) -> Option<OrganizationId> {
        self.settings
            .as_ref()
            .and_then(|file| file.read().default_org_id)
    }

    pub fn save_default_org(&self, org: OrganizationId) -> Result<(), CredentialError> {
        let file = self.settings.as_ref().ok_or(CredentialError::NoConfigDir)?;
        file.write(&Settings {
            default_org_id: Some(org),
        })
    }
}
