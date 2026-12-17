#![forbid(unsafe_code)]
//! `org`, the command-line client (ADR-0047): device-flow sign-in, organizations and todos over the
//! client crate. The binary reads the environment and picks the transport; everything a command
//! does is here, against a [`Context`] a test can build over a fake transport.

mod args;
mod auth_commands;
mod cli_error;
mod config_commands;
mod context;
mod device_flow;
mod orgs_commands;
mod output;
mod run;
mod todos_commands;

pub use args::{AuthCommand, Cli, Command, ConfigCommand, OrgFlag, OrgsCommand, TodosCommand};
pub use cli_error::CliError;
pub use context::{BrowserOpener, Context};
pub use output::Output;
pub use run::run;

#[cfg(test)]
mod auth_commands_test;
#[cfg(test)]
mod cli_error_test;
#[cfg(test)]
mod config_commands_test;
#[cfg(test)]
mod orgs_commands_test;
#[cfg(test)]
mod output_test;
#[cfg(test)]
mod run_integration_test;
#[cfg(test)]
mod run_test;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod todos_commands_test;
