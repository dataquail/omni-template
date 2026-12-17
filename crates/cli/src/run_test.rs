use clap::Parser;
use client::TransportKind;
use pretty_assertions::assert_eq;

use crate::Cli;
use crate::testing::{FakeServer, Session, ok};

#[tokio::test]
async fn no_command_points_at_the_help() {
    let session = Session::new(FakeServer::new());

    assert_eq!(
        session.run(&[]).await,
        ok("Run `org --help` to see available commands.\n")
    );
}

#[test]
fn the_transport_defaults_to_http_and_takes_in_process() {
    let parsed = [
        Cli::try_parse_from(["org"]).unwrap().transport,
        Cli::try_parse_from(["org", "--transport", "in-process", "orgs", "list"])
            .unwrap()
            .transport,
    ];

    assert_eq!(parsed, [TransportKind::Http, TransportKind::InProcess]);
}

#[test]
fn an_id_that_is_not_a_uuid_is_refused_before_anything_is_sent() {
    let refused = Cli::try_parse_from(["org", "todos", "list", "--org", "acme"]);

    assert!(refused.is_err());
}

#[test]
fn the_help_lists_every_command() {
    let help = Cli::try_parse_from(["org", "--help"])
        .unwrap_err()
        .to_string();

    for command in ["auth", "orgs", "todos", "config"] {
        assert!(help.contains(command), "{help}");
    }
}
