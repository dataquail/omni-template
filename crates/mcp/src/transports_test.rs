use std::sync::Arc;

use pretty_assertions::assert_eq;

use http::Request;
use omni_runtime::{HttpClient, ReqwestHttpClient};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use rmcp::ServiceExt;

use crate::testing::{FakeServer, server};
use crate::{serve_session, serve_streamable_http};

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"transports-test","version":"0"}}}"#;

#[tokio::test]
async fn answers_initialize_over_streamable_http_at_mcp() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let served = tokio::spawn(serve_streamable_http(
        listener,
        server(&FakeServer::new(), None),
        async {
            let _ = stopped.await;
        },
    ));
    let http: Arc<dyn HttpClient> = Arc::new(ReqwestHttpClient::new().unwrap());

    let response = http
        .fetch(
            Request::post(format!("http://{address}/mcp"))
                .header("content-type", "application/json")
                .header("accept", "application/json, text/event-stream")
                .body(INITIALIZE.as_bytes().to_vec())
                .unwrap(),
        )
        .await
        .unwrap();
    stop.send(()).unwrap();
    served.await.unwrap().unwrap();

    let body = String::from_utf8(response.body().clone()).unwrap();
    assert_eq!(response.status(), 200, "{body}");
    assert!(body.contains(r#""name":"org-mcp""#), "{body}");
}

#[tokio::test]
async fn a_session_answers_until_its_client_closes_the_stream() {
    let (server_side, client_side) = tokio::io::duplex(64 * 1024);
    let session = tokio::spawn(serve_session(
        server(&FakeServer::new(), None),
        tokio::io::split(server_side),
    ));

    let client = ().serve(client_side).await.unwrap();
    let tools = client.list_all_tools().await.unwrap().len();
    client.cancel().await.unwrap();

    assert_eq!((tools, session.await.unwrap()), (5, Ok(())));
}
