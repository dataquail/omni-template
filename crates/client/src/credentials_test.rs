use std::sync::Arc;

use keyring_core::mock;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use crate::settings_file_test::ScratchDir;
use crate::{CredentialError, Credentials, KeychainSecretStore, SettingsFile};

fn credentials(dir: Option<&ScratchDir>, env_token: Option<&str>) -> Credentials {
    Credentials::new(
        Arc::new(KeychainSecretStore::over(mock::Store::new().unwrap())),
        dir.map(|dir| SettingsFile::in_dir(&dir.0)),
        env_token.map(str::to_owned),
    )
}

#[test]
fn the_environment_token_wins_over_the_stored_one() {
    let credentials = credentials(None, Some("pat_env"));
    credentials.save_token("pat_stored").unwrap();

    assert_eq!(credentials.token(), Ok(Some("pat_env".to_owned())));
}

#[test]
fn without_an_environment_token_the_stored_one_is_used_until_cleared() {
    let credentials = credentials(None, None);

    credentials.save_token("pat_stored").unwrap();
    let stored = credentials.token();
    credentials.clear_token().unwrap();

    assert_eq!(
        (stored, credentials.token()),
        (Ok(Some("pat_stored".to_owned())), Ok(None))
    );
}

#[test]
fn remembers_the_default_organization() {
    let dir = ScratchDir::new();
    let credentials = credentials(Some(&dir), None);
    let org = Uuid::new_v4().into();

    let before = credentials.default_org();
    credentials.save_default_org(org).unwrap();

    assert_eq!((before, credentials.default_org()), (None, Some(org)));
}

#[test]
fn without_a_config_dir_there_is_no_default_organization_to_save() {
    let credentials = credentials(None, None);

    assert_eq!(
        (
            credentials.default_org(),
            credentials.save_default_org(Uuid::nil().into())
        ),
        (None, Err(CredentialError::NoConfigDir))
    );
}
