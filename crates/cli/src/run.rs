use crate::args::{Cli, Command};
use crate::cli_error::CliError;
use crate::context::Context;
use crate::output::Output;
use crate::{auth_commands, config_commands, orgs_commands, todos_commands};

/// Runs the parsed command line against `context`, writing to `output`.
pub async fn run(cli: Cli, context: &Context, output: &mut Output) -> Result<(), CliError> {
    match cli.command {
        None => {
            output.notice("Run `org --help` to see available commands.");
            Ok(())
        }
        Some(Command::Auth(command)) => auth_commands::run(command, context, output).await,
        Some(Command::Orgs(command)) => orgs_commands::run(command, context, output).await,
        Some(Command::Todos(command)) => todos_commands::run(command, context, output).await,
        Some(Command::Config(command)) => config_commands::run(&command, context, output),
    }
}
