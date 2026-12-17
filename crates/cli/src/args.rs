use clap::{Args, Parser, Subcommand};
use client::TransportKind;
use contracts::ids::{OrganizationId, TodoId};

#[derive(Debug, Parser)]
#[command(
    name = "org",
    version,
    about = "Command-line client: device-flow sign-in, organizations and todos."
)]
pub struct Cli {
    /// Print each result as JSON on stdout.
    #[arg(long, global = true)]
    pub json: bool,
    /// How to reach the application: `http` (`APP_API_URL`) or `in-process` (`DATABASE_URL` and the
    /// server's environment).
    #[arg(long, global = true, env = "APP_TRANSPORT", default_value = "http")]
    pub transport: TransportKind,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Sign in, check the stored token, sign out.
    #[command(subcommand)]
    Auth(AuthCommand),
    /// The organizations you belong to.
    #[command(subcommand)]
    Orgs(OrgsCommand),
    /// An organization's todos.
    #[command(subcommand)]
    Todos(TodosCommand),
    /// Local settings.
    #[command(subcommand)]
    Config(ConfigCommand),
}

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Sign in through the device flow, or store a personal access token.
    Login {
        /// Store a pre-minted personal access token instead of running the device flow.
        #[arg(long)]
        with_token: Option<String>,
    },
    /// Whether the stored token still authenticates.
    Status,
    /// Forget the stored token.
    Logout,
}

#[derive(Debug, Subcommand)]
pub enum OrgsCommand {
    List,
}

#[derive(Debug, Clone, Copy, Args)]
pub struct OrgFlag {
    /// Organization id (defaults to the configured organization).
    #[arg(long, short = 'o')]
    pub org: Option<OrganizationId>,
}

#[derive(Debug, Subcommand)]
pub enum TodosCommand {
    List {
        #[command(flatten)]
        org: OrgFlag,
    },
    Create {
        #[command(flatten)]
        org: OrgFlag,
        title: String,
    },
    Complete {
        #[command(flatten)]
        org: OrgFlag,
        id: TodoId,
    },
    Remove {
        #[command(flatten)]
        org: OrgFlag,
        id: TodoId,
    },
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// The organization todo commands use when `--org` is not given.
    SetOrg { org_id: OrganizationId },
}
