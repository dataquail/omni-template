use serde::Deserialize;

/// Why a [`crate::Client`] call did not succeed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClientError {
    /// The server answered with a tagged error body (`{"_tag": …, "message": …}`).
    #[error("{tag} ({status}): {message}")]
    Api {
        status: u16,
        tag: String,
        message: String,
    },
    /// The server answered with an error status and no tagged body (a defect's empty 500).
    #[error("the server answered {status} without a declared error")]
    Unexpected { status: u16 },
    #[error("could not reach the server at {base_url}: {reason}")]
    Unreachable { base_url: String, reason: String },
    #[error("the response did not decode: {0}")]
    Decode(String),
    #[error("the request could not be built: {0}")]
    InvalidRequest(String),
}

#[derive(Deserialize)]
struct TaggedBody {
    #[serde(rename = "_tag")]
    tag: String,
    #[serde(default)]
    message: String,
}

impl ClientError {
    pub(crate) fn from_error_response(status: u16, body: &[u8]) -> Self {
        match serde_json::from_slice::<TaggedBody>(body) {
            Ok(tagged) => Self::Api {
                status,
                tag: tagged.tag,
                message: tagged.message,
            },
            Err(_) => Self::Unexpected { status },
        }
    }

    /// The contract error's `_tag`, when the server declared one.
    pub fn tag(&self) -> Option<&str> {
        match self {
            Self::Api { tag, .. } => Some(tag),
            Self::Unexpected { .. }
            | Self::Unreachable { .. }
            | Self::Decode(_)
            | Self::InvalidRequest(_) => None,
        }
    }

    /// One sentence for a person reading a terminal or an agent reading a tool result.
    pub fn describe(&self) -> String {
        match self {
            Self::Api { tag, message, .. } => describe_tag(tag, message),
            Self::Unexpected { status } => format!("Request failed (HTTP {status})."),
            Self::Unreachable { base_url, .. } => {
                format!("Could not reach the server at {base_url}.")
            }
            Self::Decode(reason) => format!("The server's response could not be read: {reason}"),
            Self::InvalidRequest(reason) => format!("The request could not be built: {reason}"),
        }
    }
}

fn describe_tag(tag: &str, message: &str) -> String {
    match tag {
        "Unauthorized" => "Not authorized: the token is invalid or expired.".to_owned(),
        "Forbidden" => "You don't have access to that organization or resource.".to_owned(),
        "ServiceUnavailable" => {
            "The server is temporarily unavailable. Try again shortly.".to_owned()
        }
        "CliTodoNotFoundError" if !message.is_empty() => format!("{message}."),
        "CliTodoNotFoundError" => "Todo not found.".to_owned(),
        "DeviceTokenExpired" => "The device code expired before approval.".to_owned(),
        "DeviceCodeNotFound" => "That device code is invalid.".to_owned(),
        other => format!("Request failed ({other})."),
    }
}
