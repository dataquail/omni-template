use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

pub const DEFAULT_API_URL: &str = "http://localhost:3001";

const CONFIG_DIR_NAME: &str = "org-cli";

/// How a client reaches the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransportKind {
    /// HTTP to `APP_API_URL`.
    #[default]
    Http,
    /// The application composed in this process over `DATABASE_URL`, its router called in memory.
    InProcess,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown transport {0:?}: expected \"http\" or \"in-process\"")]
pub struct UnknownTransport(String);

impl FromStr for TransportKind {
    type Err = UnknownTransport;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw {
            "http" => Ok(Self::Http),
            "in-process" => Ok(Self::InProcess),
            other => Err(UnknownTransport(other.to_owned())),
        }
    }
}

impl fmt::Display for TransportKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Http => "http",
            Self::InProcess => "in-process",
        })
    }
}

/// What the CLI and the MCP server read from their environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientEnvironment {
    /// `APP_API_URL`, the server the HTTP transport calls.
    pub api_url: String,
    /// `APP_API_TOKEN`: a pre-minted token that wins over the keychain (CI, MCP clients).
    pub api_token: Option<String>,
    /// `$XDG_CONFIG_HOME/org-cli`, else `$HOME/.config/org-cli`.
    pub config_dir: Option<PathBuf>,
}

impl ClientEnvironment {
    pub fn from_env() -> Self {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let set = |name: &str| lookup(name).filter(|value| !value.is_empty());
        let config_base = set("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| set("HOME").map(|home| PathBuf::from(home).join(".config")))
            .or_else(|| set("APPDATA").map(PathBuf::from));
        Self {
            api_url: set("APP_API_URL").unwrap_or_else(|| DEFAULT_API_URL.to_owned()),
            api_token: set("APP_API_TOKEN"),
            config_dir: config_base.map(|base| base.join(CONFIG_DIR_NAME)),
        }
    }
}
