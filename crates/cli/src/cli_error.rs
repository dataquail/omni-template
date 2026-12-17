use client::{ClientError, CredentialError};

/// The one line a failed command prints before exiting non-zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliError {
    pub message: String,
    /// The contract error's `_tag`, when the server declared one.
    pub tag: Option<String>,
}

impl CliError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            tag: None,
        }
    }
}

const SIGN_IN_AGAIN: &str = " Run `org auth login`.";

impl From<ClientError> for CliError {
    fn from(error: ClientError) -> Self {
        let hint = match error.tag() {
            Some("Unauthorized" | "DeviceTokenExpired" | "DeviceCodeNotFound") => SIGN_IN_AGAIN,
            _ => "",
        };
        Self {
            message: format!("{}{hint}", error.describe()),
            tag: error.tag().map(str::to_owned),
        }
    }
}

impl From<CredentialError> for CliError {
    fn from(error: CredentialError) -> Self {
        Self::new(error.to_string())
    }
}
