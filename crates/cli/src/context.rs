use std::sync::Arc;

use client::{Client, Credentials};
use contracts::ids::OrganizationId;

use crate::cli_error::CliError;

/// Opens a URL in the user's browser, best effort.
pub type BrowserOpener = Arc<dyn Fn(&str) + Send + Sync>;

/// What a command runs against: the client (no token yet), the credentials, and the browser.
#[derive(Clone)]
pub struct Context {
    pub client: Client,
    pub credentials: Credentials,
    pub open_browser: BrowserOpener,
}

impl Context {
    /// The client carrying the resolved token, or the nudge to sign in.
    pub(crate) fn authed_client(&self) -> Result<Client, CliError> {
        match self.credentials.token()? {
            Some(token) => Ok(self.client.clone().with_token(token)),
            None => Err(CliError::new(
                "Not authenticated. Run `org auth login`, or set APP_API_TOKEN.",
            )),
        }
    }

    /// `--org` when given, else the configured default.
    pub(crate) fn resolve_org(
        &self,
        explicit: Option<OrganizationId>,
    ) -> Result<OrganizationId, CliError> {
        explicit
            .or_else(|| self.credentials.default_org())
            .ok_or_else(|| {
                CliError::new(
                    "No organization selected. Pass --org <id> or run `org config set-org <id>`.",
                )
            })
    }
}
