use crate::args::AuthCommand;
use crate::cli_error::CliError;
use crate::context::Context;
use crate::device_flow::{instructions, poll_for_token};
use crate::output::Output;

/// Enough of a token to recognise it, never the whole secret.
pub(crate) fn mask_token(token: &str) -> String {
    let length = token.chars().count();
    if length <= 16 {
        return format!("{}…", token.chars().take(4).collect::<String>());
    }
    let head: String = token.chars().take(12).collect();
    let tail: String = token.chars().skip(length - 4).collect();
    format!("{head}…{tail}")
}

pub(crate) async fn run(
    command: AuthCommand,
    context: &Context,
    output: &mut Output,
) -> Result<(), CliError> {
    match command {
        AuthCommand::Login {
            with_token: Some(token),
        } => {
            context
                .client
                .clone()
                .with_token(token.clone())
                .list_my_organizations()
                .await?;
            context.credentials.save_token(&token)?;
            output.result(
                &["✓ Token stored and verified.".to_owned()],
                &serde_json::json!({ "authenticated": true }),
            );
        }
        AuthCommand::Login { with_token: None } => {
            let start = context.client.device_start().await?;
            output.notice(&instructions(&start));
            (context.open_browser)(&start.verification_uri_complete);
            let token = poll_for_token(&context.client, &start).await?;
            context.credentials.save_token(&token)?;
            output.result(
                &["✓ Authenticated! You're signed in.".to_owned()],
                &serde_json::json!({ "authenticated": true }),
            );
        }
        AuthCommand::Status => status(context, output).await?,
        AuthCommand::Logout => {
            context.credentials.clear_token()?;
            output.result(
                &["Logged out: local credentials cleared. The token stays valid server-side until it expires; revoke it in the web UI to invalidate it now.".to_owned()],
                &serde_json::json!({ "loggedOut": true }),
            );
        }
    }
    Ok(())
}

async fn status(context: &Context, output: &mut Output) -> Result<(), CliError> {
    let Some(token) = context.credentials.token()? else {
        output.result(
            &["Not authenticated. Run `org auth login`.".to_owned()],
            &serde_json::json!({ "authenticated": false, "token": null }),
        );
        return Ok(());
    };
    let masked = mask_token(&token);
    match context
        .client
        .clone()
        .with_token(token)
        .list_my_organizations()
        .await
    {
        Ok(_) => output.result(
            &[format!("Authenticated (token {masked}).")],
            &serde_json::json!({ "authenticated": true, "token": masked }),
        ),
        Err(error) if error.tag() == Some("Unauthorized") => output.result(
            &["Token is invalid or expired. Run `org auth login`.".to_owned()],
            &serde_json::json!({ "authenticated": false, "token": masked }),
        ),
        Err(error) => return Err(error.into()),
    }
    Ok(())
}
