use std::str::FromStr;

use client::{Client, ClientError, Credentials};
use contracts::ids::{OrganizationId, TodoId};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ErrorData, ServerHandler, schemars, tool, tool_handler, tool_router};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OrgArguments {
    /// Organization id
    pub org_id: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateTodoArguments {
    /// Organization id
    pub org_id: String,
    /// Todo title
    pub title: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct TodoArguments {
    /// Organization id
    pub org_id: String,
    /// Todo id
    pub todo_id: String,
}

/// A tool's answer: the result to show, or the message of the error result to show instead.
type Outcome = Result<CallToolResult, String>;

fn text(message: impl Into<String>) -> Vec<ContentBlock> {
    vec![ContentBlock::text(message)]
}

fn failed(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(text(message))
}

fn json<T: Serialize>(value: &T) -> CallToolResult {
    CallToolResult::success(text(
        serde_json::to_string_pretty(value).unwrap_or_default(),
    ))
}

fn client_failed(error: ClientError) -> String {
    error.describe()
}

fn id<T: FromStr>(name: &str, raw: &str) -> Result<T, String> {
    raw.parse()
        .map_err(|_| format!("{name} {raw:?} is not a valid id."))
}

fn answered(outcome: Outcome) -> Result<CallToolResult, ErrorData> {
    Ok(outcome.unwrap_or_else(failed))
}

/// The tools, over a client and the credentials resolved on every call.
#[derive(Clone)]
pub struct OrgMcpServer {
    client: Client,
    credentials: Credentials,
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl OrgMcpServer {
    pub fn new(client: Client, credentials: Credentials) -> Self {
        Self {
            client,
            credentials,
            tool_router: Self::tool_router(),
        }
    }

    fn authed(&self) -> Result<Client, String> {
        match self.credentials.token() {
            Ok(Some(token)) => Ok(self.client.clone().with_token(token)),
            Ok(None) => Err(
                "Not authenticated. Set APP_API_TOKEN, or run `org auth login` with the CLI."
                    .to_owned(),
            ),
            Err(error) => Err(error.to_string()),
        }
    }

    #[tool(description = "List the organizations the authenticated user belongs to.")]
    async fn list_organizations(&self) -> Result<CallToolResult, ErrorData> {
        answered(
            async {
                let organizations = self
                    .authed()?
                    .list_my_organizations()
                    .await
                    .map_err(client_failed)?;
                Ok(json(&organizations))
            }
            .await,
        )
    }

    #[tool(description = "List the todos in an organization.")]
    async fn list_todos(
        &self,
        Parameters(arguments): Parameters<OrgArguments>,
    ) -> Result<CallToolResult, ErrorData> {
        answered(
            async {
                let org: OrganizationId = id("orgId", &arguments.org_id)?;
                let todos = self
                    .authed()?
                    .list_todos(org)
                    .await
                    .map_err(client_failed)?;
                Ok(json(&todos))
            }
            .await,
        )
    }

    #[tool(description = "Create a todo in an organization.")]
    async fn create_todo(
        &self,
        Parameters(arguments): Parameters<CreateTodoArguments>,
    ) -> Result<CallToolResult, ErrorData> {
        answered(
            async {
                let org: OrganizationId = id("orgId", &arguments.org_id)?;
                let todo = self
                    .authed()?
                    .create_todo(org, &arguments.title)
                    .await
                    .map_err(client_failed)?;
                Ok(json(&todo))
            }
            .await,
        )
    }

    #[tool(description = "Mark a todo as done.")]
    async fn complete_todo(
        &self,
        Parameters(arguments): Parameters<TodoArguments>,
    ) -> Result<CallToolResult, ErrorData> {
        answered(
            async {
                let org: OrganizationId = id("orgId", &arguments.org_id)?;
                let todo: TodoId = id("todoId", &arguments.todo_id)?;
                let completed = self
                    .authed()?
                    .complete_todo(org, todo)
                    .await
                    .map_err(client_failed)?;
                Ok(json(&completed))
            }
            .await,
        )
    }

    #[tool(description = "Delete a todo from an organization.")]
    async fn remove_todo(
        &self,
        Parameters(arguments): Parameters<TodoArguments>,
    ) -> Result<CallToolResult, ErrorData> {
        answered(
            async {
                let org: OrganizationId = id("orgId", &arguments.org_id)?;
                let todo: TodoId = id("todoId", &arguments.todo_id)?;
                self.authed()?
                    .remove_todo(org, todo)
                    .await
                    .map_err(client_failed)?;
                Ok(CallToolResult::success(text(format!(
                    "Removed todo {todo}."
                ))))
            }
            .await,
        )
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for OrgMcpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("org-mcp", env!("CARGO_PKG_VERSION")))
    }
}
