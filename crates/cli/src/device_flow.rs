use std::time::Duration;

use client::Client;
use contracts::cli_auth::DeviceStartResponse;

use crate::cli_error::CliError;

/// Polls the token endpoint every `interval` seconds while the grant is pending, for at most the
/// grant's lifetime.
pub(crate) async fn poll_for_token(
    client: &Client,
    start: &DeviceStartResponse,
) -> Result<String, CliError> {
    let interval = start.interval.max(1);
    let pause = Duration::from_secs(interval.unsigned_abs());
    let attempts = start.expires_in.max(0) / interval + 1;
    for _ in 0..attempts {
        match client.device_token(&start.device_code).await {
            Ok(token) => return Ok(token.access_token),
            Err(error) if error.tag() == Some("DeviceAuthorizationPending") => {
                tokio::time::sleep(pause).await;
            }
            Err(error) => return Err(error.into()),
        }
    }
    Err(CliError::new(
        "Timed out waiting for device approval. Try again.",
    ))
}

pub(crate) fn instructions(start: &DeviceStartResponse) -> String {
    [
        String::new(),
        "To sign in, open this URL in your browser:".to_owned(),
        String::new(),
        format!("  {}", start.verification_uri_complete),
        String::new(),
        format!("and confirm the code:  {}", start.user_code),
        String::new(),
        "Waiting for approval…".to_owned(),
    ]
    .join("\n")
}
