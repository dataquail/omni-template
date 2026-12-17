#![forbid(unsafe_code)]
//! The typed client of `CliApi` (ADR-0047). A [`Client`] speaks the contracts' endpoint table over
//! any [`omni_runtime::HttpClient`]: reqwest against a deployed server, or the application's router in
//! memory for the in-process transport. [`Credentials`] are where the CLI and the MCP server find
//! the bearer token (the environment, then the OS keychain) and the default organization.

mod client;
mod client_environment;
mod client_error;
mod credentials;
mod keychain_secret_store;
mod settings_file;

pub use client::Client;
pub use client_environment::{ClientEnvironment, DEFAULT_API_URL, TransportKind, UnknownTransport};
pub use client_error::ClientError;
pub use credentials::{CredentialError, Credentials, SecretStore};
pub use keychain_secret_store::{KeychainSecretStore, LazySecretStore, UnavailableSecretStore};
pub use settings_file::{Settings, SettingsFile};

#[cfg(test)]
mod client_environment_test;
#[cfg(test)]
mod client_error_test;
#[cfg(test)]
mod client_test;
#[cfg(test)]
mod credentials_test;
#[cfg(test)]
mod keychain_secret_store_test;
#[cfg(test)]
mod settings_file_test;
