use crate::args::OrgsCommand;
use crate::cli_error::CliError;
use crate::context::Context;
use crate::output::Output;

pub(crate) async fn run(
    command: OrgsCommand,
    context: &Context,
    output: &mut Output,
) -> Result<(), CliError> {
    match command {
        OrgsCommand::List => {
            let organizations = context.authed_client()?.list_my_organizations().await?;
            let lines = if organizations.is_empty() {
                vec!["(no organizations)".to_owned()]
            } else {
                organizations
                    .iter()
                    .map(|org| {
                        let admin = if org.is_admin { "  (admin)" } else { "" };
                        format!("{}  {}{admin}", org.id, org.name)
                    })
                    .collect()
            };
            output.result(&lines, &organizations);
            Ok(())
        }
    }
}
