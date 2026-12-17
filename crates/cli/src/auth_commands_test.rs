use pretty_assertions::assert_eq;

use crate::auth_commands::mask_token;
use crate::testing::{FakeServer, Session, failed, ok};

const START: &str = r#"{"device_code":"dc_1","user_code":"ABCD-EFGH","verification_uri":"http://app.test/device","verification_uri_complete":"http://app.test/device?code=ABCD-EFGH","interval":5,"expires_in":12}"#;
const PENDING: &str = r#"{"_tag":"DeviceAuthorizationPending","message":"authorization_pending"}"#;
const TOKEN: &str = r#"{"access_token":"pat_from_device","token_type":"Bearer","expires_at":null}"#;
const UNAUTHORIZED: &str = r#"{"_tag":"Unauthorized","message":""}"#;

const INSTRUCTIONS: &str = "\nTo sign in, open this URL in your browser:\n\n  http://app.test/device?code=ABCD-EFGH\n\nand confirm the code:  ABCD-EFGH\n\nWaiting for approval…\n";

#[tokio::test(start_paused = true)]
async fn the_device_flow_opens_the_browser_polls_while_pending_and_stores_the_token() {
    let server = FakeServer::new()
        .answer("POST /cli/device/start", 200, START)
        .answer("POST /cli/device/token", 400, PENDING)
        .answer("POST /cli/device/token", 400, PENDING)
        .answer("POST /cli/device/token", 200, TOKEN);
    let session = Session::new(server);

    let ran = session.run(&["auth", "login"]).await;

    assert_eq!(
        ran,
        ok(&format!(
            "{INSTRUCTIONS}✓ Authenticated! You're signed in.\n"
        ))
    );
    assert_eq!(
        *session.opened.lock().unwrap(),
        ["http://app.test/device?code=ABCD-EFGH"]
    );
    assert_eq!(
        session.context.credentials.token(),
        Ok(Some("pat_from_device".to_owned()))
    );
    assert_eq!(
        session.server.sent().last().map(|sent| sent.body.clone()),
        Some(r#"{"device_code":"dc_1"}"#.to_owned())
    );
}

#[tokio::test(start_paused = true)]
async fn under_json_the_instructions_go_to_stderr() {
    let server = FakeServer::new()
        .answer("POST /cli/device/start", 200, START)
        .answer("POST /cli/device/token", 200, TOKEN);
    let session = Session::new(server);

    let ran = session.run(&["--json", "auth", "login"]).await;

    assert_eq!(
        (ran.stdout.as_str(), ran.stderr.as_str()),
        ("{\n  \"authenticated\": true\n}\n", INSTRUCTIONS)
    );
}

#[tokio::test(start_paused = true)]
async fn a_grant_that_stays_pending_past_its_lifetime_times_out() {
    let server = FakeServer::new()
        .answer("POST /cli/device/start", 200, START)
        .answer("POST /cli/device/token", 400, PENDING);
    let session = Session::new(server);

    let ran = session.run(&["auth", "login"]).await;

    assert_eq!(
        (ran.ok, ran.stderr.as_str()),
        (false, "Timed out waiting for device approval. Try again.\n")
    );
    assert_eq!(session.server.sent().len(), 1 + 3);
}

#[tokio::test(start_paused = true)]
async fn an_expired_grant_stops_polling_and_says_to_sign_in_again() {
    let server = FakeServer::new()
        .answer("POST /cli/device/start", 200, START)
        .answer(
            "POST /cli/device/token",
            400,
            r#"{"_tag":"DeviceTokenExpired","message":"expired_token"}"#,
        );
    let session = Session::new(server);

    let ran = session.run(&["auth", "login"]).await;

    assert_eq!(
        (ran.ok, ran.stderr.as_str()),
        (
            false,
            "The device code expired before approval. Run `org auth login`.\n"
        )
    );
    assert_eq!(session.context.credentials.token(), Ok(None));
}

#[tokio::test]
async fn a_pasted_token_is_verified_before_it_is_stored() {
    let server = FakeServer::new().answer("GET /cli/orgs", 200, "[]");
    let session = Session::new(server);

    let ran = session
        .run(&["auth", "login", "--with-token", "pat_pasted"])
        .await;

    assert_eq!(ran, ok("✓ Token stored and verified.\n"));
    assert_eq!(
        (
            session.server.sent()[0].authorization.as_deref(),
            session.context.credentials.token()
        ),
        (Some("Bearer pat_pasted"), Ok(Some("pat_pasted".to_owned())))
    );
}

#[tokio::test]
async fn a_pasted_token_the_server_refuses_is_not_stored() {
    let server = FakeServer::new().answer("GET /cli/orgs", 401, UNAUTHORIZED);
    let session = Session::new(server);

    let ran = session
        .run(&["auth", "login", "--with-token", "pat_bad"])
        .await;

    assert_eq!(
        ran,
        failed("Not authorized: the token is invalid or expired. Run `org auth login`.\n")
    );
    assert_eq!(session.context.credentials.token(), Ok(None));
}

#[tokio::test]
async fn status_reports_each_state_of_the_stored_token() {
    let signed_out = Session::new(FakeServer::new());
    let valid = Session::new(FakeServer::new().answer("GET /cli/orgs", 200, "[]")).signed_in();
    let revoked =
        Session::new(FakeServer::new().answer("GET /cli/orgs", 401, UNAUTHORIZED)).signed_in();
    let down = Session::new(FakeServer::new().answer(
        "GET /cli/orgs",
        503,
        r#"{"_tag":"ServiceUnavailable"}"#,
    ))
    .signed_in();

    let ran = [
        signed_out.run(&["auth", "status"]).await,
        valid.run(&["auth", "status"]).await,
        revoked.run(&["auth", "status"]).await,
        down.run(&["auth", "status"]).await,
    ];

    assert_eq!(
        ran,
        [
            ok("Not authenticated. Run `org auth login`.\n"),
            ok("Authenticated (token pat_…).\n"),
            ok("Token is invalid or expired. Run `org auth login`.\n"),
            failed("The server is temporarily unavailable. Try again shortly.\n"),
        ]
    );
}

#[tokio::test]
async fn status_under_json_says_whether_the_token_authenticates() {
    let session = Session::new(FakeServer::new());

    assert_eq!(
        session.run(&["auth", "status", "--json"]).await,
        ok("{\n  \"authenticated\": false,\n  \"token\": null\n}\n")
    );
}

#[tokio::test]
async fn logout_forgets_the_stored_token() {
    let session = Session::new(FakeServer::new()).signed_in();

    let ran = session.run(&["auth", "logout"]).await;

    assert!(ran.ok && ran.stdout.starts_with("Logged out"), "{ran:?}");
    assert_eq!(session.context.credentials.token(), Ok(None));
}

#[test]
fn masks_a_token_to_a_recognisable_fragment() {
    assert_eq!(
        [
            mask_token("pat_short"),
            mask_token("pat_0123456789abcdefWXYZ")
        ],
        ["pat_…", "pat_01234567…WXYZ"]
    );
}
