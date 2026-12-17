use std::collections::HashMap;
use std::path::PathBuf;

use pretty_assertions::assert_eq;

use crate::{ClientEnvironment, DEFAULT_API_URL, TransportKind};

fn environment(vars: &[(&str, &str)]) -> ClientEnvironment {
    let vars: HashMap<String, String> = vars
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    ClientEnvironment::from_lookup(|name| vars.get(name).cloned())
}

#[test]
fn defaults_to_the_local_server_and_no_token() {
    assert_eq!(
        environment(&[]),
        ClientEnvironment {
            api_url: DEFAULT_API_URL.to_owned(),
            api_token: None,
            config_dir: None,
        }
    );
}

#[test]
fn reads_the_url_and_the_token() {
    let read = environment(&[
        ("APP_API_URL", "https://api.example"),
        ("APP_API_TOKEN", "pat_ci"),
    ]);

    assert_eq!(
        (read.api_url.as_str(), read.api_token.as_deref()),
        ("https://api.example", Some("pat_ci"))
    );
}

#[test]
fn an_empty_token_is_no_token() {
    assert_eq!(environment(&[("APP_API_TOKEN", "")]).api_token, None);
}

#[test]
fn the_config_dir_prefers_xdg_then_home_then_appdata() {
    let dirs = [
        environment(&[("XDG_CONFIG_HOME", "/xdg"), ("HOME", "/home/me")]),
        environment(&[("HOME", "/home/me")]),
        environment(&[("APPDATA", "C:/Users/me/AppData")]),
    ]
    .map(|read| read.config_dir);

    assert_eq!(
        dirs,
        [
            Some(PathBuf::from("/xdg/org-cli")),
            Some(PathBuf::from("/home/me/.config/org-cli")),
            Some(PathBuf::from("C:/Users/me/AppData/org-cli")),
        ]
    );
}

#[test]
fn reads_the_ambient_environment() {
    assert!(!ClientEnvironment::from_env().api_url.is_empty());
}

#[test]
fn parses_and_displays_each_transport() {
    let parsed: Vec<Result<TransportKind, String>> = ["http", "in-process", "grpc"]
        .iter()
        .map(|raw| {
            raw.parse::<TransportKind>()
                .map_err(|error| error.to_string())
        })
        .collect();

    assert_eq!(
        parsed,
        [
            Ok(TransportKind::Http),
            Ok(TransportKind::InProcess),
            Err(r#"unknown transport "grpc": expected "http" or "in-process""#.to_owned()),
        ]
    );
    assert_eq!(
        [TransportKind::Http, TransportKind::InProcess].map(|kind| kind.to_string()),
        ["http", "in-process"]
    );
    assert_eq!(TransportKind::default(), TransportKind::Http);
}
