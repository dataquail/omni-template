use pretty_assertions::assert_eq;

use crate::ClientError;

fn api(tag: &str, message: &str) -> ClientError {
    ClientError::Api {
        status: 400,
        tag: tag.to_owned(),
        message: message.to_owned(),
    }
}

#[test]
fn describes_each_contract_error_a_cli_call_declares() {
    let described: Vec<String> = [
        api("Unauthorized", ""),
        api("Forbidden", ""),
        api("ServiceUnavailable", ""),
        api("CliTodoNotFoundError", "Todo with id x not found"),
        api("CliTodoNotFoundError", ""),
        api("DeviceTokenExpired", "expired_token"),
        api("DeviceCodeNotFound", "invalid device code"),
        api("Conflict", ""),
    ]
    .iter()
    .map(ClientError::describe)
    .collect();

    assert_eq!(
        described,
        [
            "Not authorized: the token is invalid or expired.",
            "You don't have access to that organization or resource.",
            "The server is temporarily unavailable. Try again shortly.",
            "Todo with id x not found.",
            "Todo not found.",
            "The device code expired before approval.",
            "That device code is invalid.",
            "Request failed (Conflict).",
        ]
    );
}

#[test]
fn describes_the_failures_that_carry_no_tag() {
    let described: Vec<String> = [
        ClientError::Unexpected { status: 500 },
        ClientError::Unreachable {
            base_url: "http://api.test".to_owned(),
            reason: "refused".to_owned(),
        },
        ClientError::Decode("eof".to_owned()),
        ClientError::InvalidRequest("bad uri".to_owned()),
    ]
    .iter()
    .map(ClientError::describe)
    .collect();

    assert_eq!(
        described,
        [
            "Request failed (HTTP 500).",
            "Could not reach the server at http://api.test.",
            "The server's response could not be read: eof",
            "The request could not be built: bad uri",
        ]
    );
}

#[test]
fn only_a_contract_error_has_a_tag() {
    assert_eq!(
        (
            api("Forbidden", "").tag(),
            ClientError::Unexpected { status: 500 }.tag()
        ),
        (Some("Forbidden"), None)
    );
}

#[test]
fn a_tagged_body_without_a_message_decodes_with_an_empty_one() {
    assert_eq!(
        ClientError::from_error_response(401, br#"{"_tag":"Unauthorized"}"#),
        ClientError::Api {
            status: 401,
            tag: "Unauthorized".to_owned(),
            message: String::new(),
        }
    );
}

#[test]
fn displays_the_tag_status_and_message() {
    assert_eq!(api("Forbidden", "no").to_string(), "Forbidden (400): no");
}
