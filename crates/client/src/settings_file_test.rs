use std::path::PathBuf;

use pretty_assertions::assert_eq;
use uuid::Uuid;

use crate::{CredentialError, Settings, SettingsFile};

/// A directory of the test's own under the system temp dir, removed when dropped.
pub(crate) struct ScratchDir(pub PathBuf);

impl ScratchDir {
    pub(crate) fn new() -> Self {
        Self(std::env::temp_dir().join(format!("client-test-{}", Uuid::new_v4())))
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_missing_file_is_the_empty_settings() {
    let dir = ScratchDir::new();

    assert_eq!(SettingsFile::in_dir(&dir.0).read(), Settings::default());
}

#[test]
fn round_trips_the_default_organization_and_creates_the_directory() {
    let dir = ScratchDir::new();
    let file = SettingsFile::in_dir(&dir.0.join("nested"));
    let settings = Settings {
        default_org_id: Some(Uuid::nil().into()),
    };

    file.write(&settings).unwrap();

    assert_eq!(file.read(), settings);
    assert_eq!(
        std::fs::read_to_string(file.path()).unwrap(),
        "{\n  \"defaultOrgId\": \"00000000-0000-0000-0000-000000000000\"\n}\n"
    );
}

#[test]
fn an_unparseable_file_is_the_empty_settings() {
    let dir = ScratchDir::new();
    let file = SettingsFile::in_dir(&dir.0);
    std::fs::create_dir_all(&dir.0).unwrap();
    std::fs::write(file.path(), "{ not json").unwrap();

    assert_eq!(file.read(), Settings::default());
}

#[test]
fn a_write_that_cannot_create_the_directory_names_the_file() {
    let dir = ScratchDir::new();
    std::fs::create_dir_all(&dir.0).unwrap();
    let blocker = dir.0.join("blocker");
    std::fs::write(&blocker, "a file where the directory would go").unwrap();
    let file = SettingsFile::in_dir(&blocker);

    let failed = file.write(&Settings::default());

    assert!(
        matches!(&failed, Err(CredentialError::Settings { path, .. }) if path.ends_with("config.json")),
        "{failed:?}"
    );
}
