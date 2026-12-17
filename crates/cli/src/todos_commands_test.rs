use pretty_assertions::assert_eq;

use crate::testing::{FakeServer, ORG, Session, TODO, failed, ok, todo_json};

fn todos_route() -> String {
    format!("/cli/orgs/{ORG}/todos")
}

#[tokio::test]
async fn lists_an_organizations_todos_with_their_checkboxes() {
    let server = FakeServer::new().answer(
        &format!("GET {}", todos_route()),
        200,
        &format!("[{}]", todo_json(true)),
    );
    let session = Session::new(server).signed_in();

    let ran = session.run(&["todos", "list", "--org", ORG]).await;

    assert_eq!(ran, ok(&format!("[x] {TODO}  Ship it\n")));
    assert_eq!(
        session.server.sent()[0].authorization.as_deref(),
        Some("Bearer pat_stored_token")
    );
}

#[tokio::test]
async fn an_empty_list_says_so() {
    let server = FakeServer::new().answer(&format!("GET {}", todos_route()), 200, "[]");
    let session = Session::new(server).signed_in();

    assert_eq!(
        session.run(&["todos", "list", "-o", ORG]).await,
        ok("(no todos)\n")
    );
}

#[tokio::test]
async fn uses_the_configured_organization_when_no_flag_is_given() {
    let server = FakeServer::new().answer(
        &format!("GET {}", todos_route()),
        200,
        &format!("[{}]", todo_json(false)),
    );
    let session = Session::new(server).signed_in();
    session.run(&["config", "set-org", ORG]).await;

    let ran = session.run(&["todos", "list"]).await;

    assert_eq!(ran, ok(&format!("[ ] {TODO}  Ship it\n")));
}

#[tokio::test]
async fn without_an_organization_the_command_asks_for_one() {
    let session = Session::new(FakeServer::new()).signed_in();

    assert_eq!(
        session.run(&["todos", "list"]).await,
        failed("No organization selected. Pass --org <id> or run `org config set-org <id>`.\n")
    );
}

#[tokio::test]
async fn creates_completes_and_removes_a_todo() {
    let server = FakeServer::new()
        .answer(&format!("POST {}", todos_route()), 200, &todo_json(false))
        .answer(
            &format!("POST {}/{TODO}/complete", todos_route()),
            200,
            &todo_json(true),
        )
        .answer(&format!("DELETE {}/{TODO}", todos_route()), 200, "");
    let session = Session::new(server).signed_in();

    let ran = [
        session
            .run(&["todos", "create", "-o", ORG, "Ship it"])
            .await,
        session.run(&["todos", "complete", "-o", ORG, TODO]).await,
        session.run(&["todos", "remove", "-o", ORG, TODO]).await,
    ];

    assert_eq!(
        ran,
        [
            ok(&format!("Created {TODO}: Ship it\n")),
            ok(&format!("Completed {TODO}: Ship it\n")),
            ok(&format!("Removed {TODO}.\n")),
        ]
    );
    assert_eq!(session.server.sent()[0].body, r#"{"title":"Ship it"}"#);
}

#[tokio::test]
async fn json_prints_the_contract_value() {
    let server = FakeServer::new()
        .answer(&format!("POST {}", todos_route()), 200, &todo_json(false))
        .answer(&format!("DELETE {}/{TODO}", todos_route()), 200, "");
    let session = Session::new(server).signed_in();

    let created = session
        .run(&["--json", "todos", "create", "-o", ORG, "Ship it"])
        .await;
    let removed = session
        .run(&["todos", "remove", "-o", ORG, TODO, "--json"])
        .await;

    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&created.stdout).unwrap(),
        serde_json::json!({ "id": TODO, "title": "Ship it", "completed": false })
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&removed.stdout).unwrap(),
        serde_json::json!({ "removed": TODO })
    );
}

#[tokio::test]
async fn a_missing_todo_is_the_servers_message() {
    let server = FakeServer::new().answer(
        &format!("POST {}/{TODO}/complete", todos_route()),
        404,
        &format!(r#"{{"_tag":"CliTodoNotFoundError","message":"Todo with id {TODO} not found"}}"#),
    );
    let session = Session::new(server).signed_in();

    let ran = session.run(&["todos", "complete", "-o", ORG, TODO]).await;
    let as_json = session
        .run(&["--json", "todos", "complete", "-o", ORG, TODO])
        .await;

    assert_eq!(ran, failed(&format!("Todo with id {TODO} not found.\n")));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&as_json.stderr).unwrap(),
        serde_json::json!({
            "_tag": "CliTodoNotFoundError",
            "message": format!("Todo with id {TODO} not found."),
        })
    );
}

#[tokio::test]
async fn without_a_token_a_todo_command_asks_to_sign_in() {
    let session = Session::new(FakeServer::new());

    assert_eq!(
        session.run(&["todos", "list", "-o", ORG]).await,
        failed("Not authenticated. Run `org auth login`, or set APP_API_TOKEN.\n")
    );
}
