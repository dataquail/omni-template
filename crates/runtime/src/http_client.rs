use async_trait::async_trait;
use http::{Request, Response};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the request could not be sent: {message}")]
pub struct HttpClientError {
    pub message: String,
}

impl HttpClientError {
    pub(crate) fn unsent(error: impl std::fmt::Display) -> Self {
        Self {
            message: error.to_string(),
        }
    }
}

/// Outbound HTTP for every adapter that calls another system (the identity issuer, Stripe,
/// Mailpit): reqwest in a process, `fetch` or a service binding in a Worker. A redirect is
/// returned, never followed.
#[async_trait]
pub trait HttpClient: Send + Sync + 'static {
    async fn fetch(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, HttpClientError>;
}
