use pretty_assertions::assert_eq;

use crate::testing::{FakeServer, ORG, Session, failed, ok};

#[tokio::test]
async fn lists_my_organizations_marking_the_ones_i_administer() {
    let other = "0191d2a4-3333-7000-8000-000000000003";
    let server = FakeServer::new().answer(
        "GET /cli/orgs",
        200,
        &format!(
            r#"[{{"id":"{ORG}","name":"Acme","isAdmin":true}},{{"id":"{other}","name":"Beta","isAdmin":false}}]"#
        ),
    );
    let session = Session::new(server).signed_in();

    assert_eq!(
        session.run(&["orgs", "list"]).await,
        ok(&format!("{ORG}  Acme  (admin)\n{other}  Beta\n"))
    );
}

#[tokio::test]
async fn no_organizations_says_so_and_json_is_an_empty_array() {
    let server = FakeServer::new().answer("GET /cli/orgs", 200, "[]");
    let session = Session::new(server).signed_in();

    assert_eq!(
        [
            session.run(&["orgs", "list"]).await,
            session.run(&["orgs", "list", "--json"]).await
        ],
        [ok("(no organizations)\n"), ok("[]\n")]
    );
}

#[tokio::test]
async fn the_environment_token_is_sent_instead_of_the_stored_one() {
    let server = FakeServer::new().answer("GET /cli/orgs", 200, "[]");
    let session = Session::with_env_token(server, Some("pat_from_env")).signed_in();

    session.run(&["orgs", "list"]).await;

    assert_eq!(
        session.server.sent()[0].authorization.as_deref(),
        Some("Bearer pat_from_env")
    );
}

#[tokio::test]
async fn an_unreachable_server_is_named() {
    let session = Session::new(FakeServer::new()).signed_in();

    assert_eq!(
        session.run(&["orgs", "list"]).await,
        failed("Could not reach the server at http://api.test.\n")
    );
}
