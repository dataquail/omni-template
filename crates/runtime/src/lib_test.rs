use axum::Router;
use axum::http::{Request, StatusCode};
use axum::response::Redirect;
use axum::routing::get;
use pretty_assertions::assert_eq;

use crate::{connect_database, outbound_http_client};

#[tokio::test]
async fn the_hosts_outbound_client_reports_a_redirect_instead_of_following_it() {
    let app = Router::new().route("/", get(|| async { Redirect::to("/elsewhere") }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await });

    let response = outbound_http_client()
        .unwrap()
        .fetch(Request::get(format!("{origin}/")).body(Vec::new()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::SEE_OTHER);
}

#[test]
fn a_database_url_the_driver_cannot_read_is_refused() {
    assert!(connect_database(&database::Config::new("postgres://localhost:99999999/app")).is_err());
}
