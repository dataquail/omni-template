//! A fake server for the command tests: canned answers by `METHOD path`, every request recorded.

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use client::{Client, Credentials, KeychainSecretStore, SettingsFile};
use http::{Request, Response};
use keyring_core::mock;
use omni_runtime::{HttpClient, HttpClientError};
use uuid::Uuid;

use crate::{Cli, Context, Output, run};

pub(crate) const ORG: &str = "0191d2a4-1111-7000-8000-000000000001";
pub(crate) const TODO: &str = "0191d2a4-2222-7000-8000-000000000002";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sent {
    pub route: String,
    pub authorization: Option<String>,
    pub body: String,
}

#[derive(Default)]
pub(crate) struct FakeServer {
    answers: Mutex<HashMap<String, Vec<(u16, String)>>>,
    sent: Mutex<Vec<Sent>>,
}

impl FakeServer {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Answers `route` with `status` and `body`; answers queue up and the last one repeats.
    pub(crate) fn answer(self: &Arc<Self>, route: &str, status: u16, body: &str) -> Arc<Self> {
        self.answers
            .lock()
            .unwrap()
            .entry(route.to_owned())
            .or_default()
            .push((status, body.to_owned()));
        Arc::clone(self)
    }

    pub(crate) fn sent(&self) -> Vec<Sent> {
        self.sent.lock().unwrap().clone()
    }
}

#[async_trait]
impl HttpClient for FakeServer {
    async fn fetch(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, HttpClientError> {
        let route = format!("{} {}", request.method(), request.uri().path());
        self.sent.lock().unwrap().push(Sent {
            route: route.clone(),
            authorization: request
                .headers()
                .get(http::header::AUTHORIZATION)
                .map(|value| value.to_str().unwrap().to_owned()),
            body: String::from_utf8(request.body().clone()).unwrap(),
        });
        let mut answers = self.answers.lock().unwrap();
        let queued = answers.get_mut(&route);
        let (status, body) = match queued {
            Some(queue) if queue.len() > 1 => queue.remove(0),
            Some(queue) => queue.first().cloned().unwrap(),
            None => {
                return Err(HttpClientError {
                    message: format!("no answer for {route}"),
                });
            }
        };
        Ok(Response::builder()
            .status(status)
            .body(body.into_bytes())
            .unwrap())
    }
}

/// A buffer a test reads back after the command wrote to it.
#[derive(Clone, Default)]
pub(crate) struct Captured(Arc<Mutex<Vec<u8>>>);

impl Captured {
    pub(crate) fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

impl Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A scratch config directory, removed when dropped.
pub(crate) struct ScratchDir(pub std::path::PathBuf);

impl ScratchDir {
    pub(crate) fn new() -> Self {
        Self(std::env::temp_dir().join(format!("cli-test-{}", Uuid::new_v4())))
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One CLI session over a fake server, a mock keychain and a scratch config directory.
pub(crate) struct Session {
    pub server: Arc<FakeServer>,
    pub context: Context,
    pub opened: Arc<Mutex<Vec<String>>>,
    _config: ScratchDir,
}

/// What one command printed, and how it ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Ran {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

impl Session {
    pub(crate) fn new(server: Arc<FakeServer>) -> Self {
        Self::with_env_token(server, None)
    }

    pub(crate) fn with_env_token(server: Arc<FakeServer>, env_token: Option<&str>) -> Self {
        let config = ScratchDir::new();
        let opened = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&opened);
        let context = Context {
            client: Client::new(Arc::<FakeServer>::clone(&server), "http://api.test"),
            credentials: Credentials::new(
                Arc::new(KeychainSecretStore::over(mock::Store::new().unwrap())),
                Some(SettingsFile::in_dir(&config.0)),
                env_token.map(str::to_owned),
            ),
            open_browser: Arc::new(move |url: &str| recorded.lock().unwrap().push(url.to_owned())),
        };
        Self {
            server,
            context,
            opened,
            _config: config,
        }
    }

    /// Parses `args` as the binary would, runs them, and prints any failure as the binary does.
    pub(crate) async fn run(&self, args: &[&str]) -> Ran {
        let cli = <Cli as clap::Parser>::try_parse_from(
            std::iter::once("org").chain(args.iter().copied()),
        )
        .unwrap();
        let (stdout, stderr) = (Captured::default(), Captured::default());
        let mut output = Output::new(cli.json, Box::new(stdout.clone()), Box::new(stderr.clone()));
        let outcome = run(cli, &self.context, &mut output).await;
        if let Err(error) = &outcome {
            output.error(error);
        }
        Ran {
            ok: outcome.is_ok(),
            stdout: stdout.text(),
            stderr: stderr.text(),
        }
    }

    pub(crate) fn signed_in(self) -> Self {
        self.context
            .credentials
            .save_token("pat_stored_token")
            .unwrap();
        self
    }
}

pub(crate) fn ok(stdout: &str) -> Ran {
    Ran {
        ok: true,
        stdout: stdout.to_owned(),
        stderr: String::new(),
    }
}

pub(crate) fn failed(stderr: &str) -> Ran {
    Ran {
        ok: false,
        stdout: String::new(),
        stderr: stderr.to_owned(),
    }
}

pub(crate) fn todo_json(completed: bool) -> String {
    format!(r#"{{"id":"{TODO}","title":"Ship it","completed":{completed}}}"#)
}
