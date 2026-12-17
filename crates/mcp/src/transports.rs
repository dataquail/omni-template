use std::future::Future;
use std::sync::Arc;

use rmcp::ServiceExt;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;

use crate::org_mcp_server::OrgMcpServer;

/// Serves one MCP session on stdin/stdout until the client closes it.
pub async fn serve_stdio(server: OrgMcpServer) -> Result<(), String> {
    serve_session(server, rmcp::transport::stdio()).await
}

/// Serves one MCP session over a byte stream pair until the client closes it.
pub async fn serve_session<R, W>(server: OrgMcpServer, (read, write): (R, W)) -> Result<(), String>
where
    R: AsyncRead + Send + Unpin + 'static,
    W: AsyncWrite + Send + Unpin + 'static,
{
    let running = server
        .serve((read, write))
        .await
        .map_err(|error| error.to_string())?;
    running
        .waiting()
        .await
        .map(drop)
        .map_err(|error| error.to_string())
}

/// Serves streamable HTTP at `/mcp` on `listener` until `shutdown` resolves.
pub async fn serve_streamable_http(
    listener: TcpListener,
    server: OrgMcpServer,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let service = StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default(),
    );
    let router = axum::Router::new().route_service("/mcp", service);
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown)
        .await
}
