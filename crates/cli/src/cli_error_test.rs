use client::{ClientError, CredentialError};
use pretty_assertions::assert_eq;

use crate::CliError;

fn api(tag: &str) -> ClientError {
    ClientError::Api {
        status: 400,
        tag: tag.to_owned(),
        message: String::new(),
    }
}

#[test]
fn errors_that_need_a_new_sign_in_say_how() {
    let messages: Vec<String> = [
        api("Unauthorized"),
        api("DeviceTokenExpired"),
        api("Forbidden"),
    ]
    .into_iter()
    .map(|error| CliError::from(error).message)
    .collect();

    assert_eq!(
        messages,
        [
            "Not authorized: the token is invalid or expired. Run `org auth login`.",
            "The device code expired before approval. Run `org auth login`.",
            "You don't have access to that organization or resource.",
        ]
    );
}

#[test]
fn a_credential_error_is_its_message() {
    assert_eq!(
        CliError::from(CredentialError::NoConfigDir),
        CliError::new("no configuration directory: set XDG_CONFIG_HOME or HOME")
    );
}
