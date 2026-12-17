use pretty_assertions::assert_eq;
use serde_json::json;

use crate::testing::{FakeServer, ORG, TODO, call, connect, server};

fn todo(completed: bool) -> String {
    format!(r#"{{"id":"{TODO}","title":"Ship it","completed":{completed}}}"#)
}

fn todos_route(method: &str, suffix: &str) -> String {
    format!("{method} /cli/orgs/{ORG}/todos{suffix}")
}

#[tokio::test]
async fn publishes_one_tool_per_cli_endpoint_and_names_itself() {
    let client = connect(server(&FakeServer::new(), None)).await;

    let mut tools: Vec<String> = client
        .list_all_tools()
        .await
        .unwrap()
        .into_iter()
        .map(|tool| tool.name.to_string())
        .collect();
    tools.sort();

    assert_eq!(
        tools,
        [
            "complete_todo",
            "create_todo",
            "list_organizations",
            "list_todos",
            "remove_todo"
        ]
    );
    assert_eq!(
        client
            .peer_info()
            .and_then(|info| info.server_info.clone())
            .map(|server| server.name),
        Some("org-mcp".to_owned())
    );
}

#[tokio::test]
async fn each_tool_answers_with_the_contract_json_using_the_environment_token() {
    let fake = FakeServer::new()
        .answer(
            "GET /cli/orgs",
            200,
            &format!(r#"[{{"id":"{ORG}","name":"Acme","isAdmin":false}}]"#),
        )
        .answer(&todos_route("GET", ""), 200, &format!("[{}]", todo(false)))
        .answer(&todos_route("POST", ""), 200, &todo(false))
        .answer(
            &todos_route("POST", &format!("/{TODO}/complete")),
            200,
            &todo(true),
        )
        .answer(&todos_route("DELETE", &format!("/{TODO}")), 200, "");
    let client = connect(server(&fake, Some("pat_env"))).await;
    let org = json!({ "orgId": ORG });
    let a_todo = json!({ "orgId": ORG, "todoId": TODO });

    let answers = [
        call(&client, "list_organizations", json!({})).await,
        call(&client, "list_todos", org).await,
        call(
            &client,
            "create_todo",
            json!({ "orgId": ORG, "title": "Ship it" }),
        )
        .await,
        call(&client, "complete_todo", a_todo.clone()).await,
        call(&client, "remove_todo", a_todo).await,
    ];

    let decoded: Vec<(bool, serde_json::Value)> = answers
        .iter()
        .take(4)
        .map(|(error, text)| (*error, serde_json::from_str(text).unwrap()))
        .collect();
    assert_eq!(
        decoded,
        [
            (
                false,
                json!([{ "id": ORG, "name": "Acme", "isAdmin": false }])
            ),
            (
                false,
                json!([{ "id": TODO, "title": "Ship it", "completed": false }])
            ),
            (
                false,
                json!({ "id": TODO, "title": "Ship it", "completed": false })
            ),
            (
                false,
                json!({ "id": TODO, "title": "Ship it", "completed": true })
            ),
        ]
    );
    assert_eq!(answers[4], (false, format!("Removed todo {TODO}.")));
    assert!(
        fake.authorizations
            .lock()
            .unwrap()
            .iter()
            .all(|authorization| authorization.as_deref() == Some("Bearer pat_env"))
    );
}

#[tokio::test]
async fn an_expected_failure_is_an_error_result() {
    let fake = FakeServer::new()
        .answer(
            &todos_route("POST", &format!("/{TODO}/complete")),
            404,
            &format!(
                r#"{{"_tag":"CliTodoNotFoundError","message":"Todo with id {TODO} not found"}}"#
            ),
        )
        .answer(
            "GET /cli/orgs",
            401,
            r#"{"_tag":"Unauthorized","message":""}"#,
        );
    let client = connect(server(&fake, Some("pat_env"))).await;

    let answers = [
        call(
            &client,
            "complete_todo",
            json!({ "orgId": ORG, "todoId": TODO }),
        )
        .await,
        call(&client, "list_organizations", json!({})).await,
        call(&client, "list_todos", json!({ "orgId": "acme" })).await,
        call(
            &client,
            "remove_todo",
            json!({ "orgId": ORG, "todoId": "x" }),
        )
        .await,
    ];

    assert_eq!(
        answers,
        [
            (true, format!("Todo with id {TODO} not found.")),
            (
                true,
                "Not authorized: the token is invalid or expired.".to_owned()
            ),
            (true, r#"orgId "acme" is not a valid id."#.to_owned()),
            (true, r#"todoId "x" is not a valid id."#.to_owned()),
        ]
    );
}

#[tokio::test]
async fn without_a_token_every_tool_says_how_to_authenticate() {
    let client = connect(server(&FakeServer::new(), None)).await;

    let answer = call(&client, "list_organizations", json!({})).await;

    assert_eq!(
        answer,
        (
            true,
            "Not authenticated. Set APP_API_TOKEN, or run `org auth login` with the CLI."
                .to_owned()
        )
    );
}
