use std::path::{Path, PathBuf};

use contracts::ids::OrganizationId;
use serde::{Deserialize, Serialize};

use crate::credentials::CredentialError;

const FILE_NAME: &str = "config.json";

/// What the CLI remembers that is not a secret.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_org_id: Option<OrganizationId>,
}

/// `config.json` in the client's configuration directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsFile {
    path: PathBuf,
}

impl SettingsFile {
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            path: dir.join(FILE_NAME),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// A missing or unreadable file is the empty settings: a first run, or a stale hand-edit,
    /// should not stop the CLI.
    pub fn read(&self) -> Settings {
        std::fs::read(&self.path)
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default()
    }

    pub fn write(&self, settings: &Settings) -> Result<(), CredentialError> {
        let failed = |reason: String| CredentialError::Settings {
            path: self.path.display().to_string(),
            reason,
        };
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|error| failed(error.to_string()))?;
        }
        let mut contents =
            serde_json::to_string_pretty(settings).map_err(|error| failed(error.to_string()))?;
        contents.push('\n');
        std::fs::write(&self.path, contents).map_err(|error| failed(error.to_string()))
    }
}
