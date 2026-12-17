use crate::args::ConfigCommand;
use crate::cli_error::CliError;
use crate::context::Context;
use crate::output::Output;

pub(crate) fn run(
    command: &ConfigCommand,
    context: &Context,
    output: &mut Output,
) -> Result<(), CliError> {
    match command {
        ConfigCommand::SetOrg { org_id } => {
            context.credentials.save_default_org(*org_id)?;
            output.result(
                &[format!("Default organization set to {org_id}.")],
                &serde_json::json!({ "defaultOrgId": org_id }),
            );
            Ok(())
        }
    }
}
