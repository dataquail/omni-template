use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use database::testing::{test_database, truncate};
use omni_cqrs::{Defect, Event};
use omni_runtime::ReqwestHttpClient;
use platform_infra::config::Config;
use platform_infra::runtime::HttpClient;
use pretty_assertions::assert_eq;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tower::ServiceExt;

use crate::{NativeHost, Schedule, compose, consume_queue_once, serve};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "NativeHostProbe")]
struct NativeHostProbe {}

impl Event for NativeHostProbe {
    const TAG: &'static str = "NativeHostProbe";
}

async fn host() -> NativeHost {
    let database = test_database().await;
    truncate(
        &database,
        &[
            "platform.event_queue",
            "platform.event_outbox",
            "platform.event_deliveries",
        ],
    )
    .await;
    compose(
        Config::for_tests(),
        database,
        Arc::new(ReqwestHttpClient::new().unwrap()),
    )
    .unwrap()
}

async fn status(host: &NativeHost, path: &str) -> StatusCode {
    host.router
        .clone()
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap()
        .status()
}

#[tokio::test]
async fn serves_the_health_check_and_the_api_from_the_composed_router() {
    let host = host().await;

    assert_eq!(status(&host, "/healthz").await, StatusCode::OK);
    assert_eq!(status(&host, "/auth/me").await, StatusCode::UNAUTHORIZED);
}

fn subscribe_probe(host: &NativeHost) -> Arc<AtomicUsize> {
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&runs);
    host.application
        .runtime
        .event_bus()
        .subscribe_after_commit("native-host-probe", move |_: NativeHostProbe| {
            counted.fetch_add(1, Ordering::SeqCst);
            async { Ok::<(), Defect>(()) }
        })
        .unwrap();
    runs
}

async fn dispatch_probe(host: &NativeHost) {
    let runtime = &host.application.runtime;
    runtime
        .unit_of_work()
        .run(async {
            runtime
                .event_bus()
                .dispatch(vec![NativeHostProbe {}.into()])
                .await
        })
        .await
        .unwrap();
}

const FAST: Schedule = Schedule {
    outbox_sweep: Duration::from_millis(20),
    session_purge: Duration::from_millis(20),
    queue_idle_poll: Duration::from_millis(10),
};

#[tokio::test]
async fn serves_over_a_socket_consumes_the_queue_runs_the_crons_and_stops_on_shutdown() {
    let host = host().await;
    let runs = subscribe_probe(&host);
    dispatch_probe(&host).await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let (stop, shutdown) = watch::channel(false);

    let observed = async {
        let health = ReqwestHttpClient::new()
            .unwrap()
            .fetch(
                Request::get(format!("{origin}/healthz"))
                    .body(Vec::new())
                    .unwrap(),
            )
            .await
            .unwrap()
            .status();
        for _ in 0..200 {
            if runs.load(Ordering::SeqCst) > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        tokio::time::sleep(Duration::from_millis(60)).await;
        stop.send(true).unwrap();
        health
    };
    let (served, health) = tokio::join!(serve(listener, host, FAST, shutdown), observed);

    assert!(served.is_ok());
    assert_eq!(health, StatusCode::OK);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn an_after_commit_reaction_reaches_its_handler_through_the_postgres_queue() {
    let host = host().await;
    let runs = subscribe_probe(&host);

    dispatch_probe(&host).await;
    let pass = consume_queue_once(&host.application).await;

    assert_eq!((pass.claimed, pass.acked), (1, 1));
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}
