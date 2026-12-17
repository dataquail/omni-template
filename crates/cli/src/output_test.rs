use pretty_assertions::assert_eq;

use crate::testing::Captured;
use crate::{CliError, Output};

fn output(json: bool) -> (Output, Captured, Captured) {
    let (out, err) = (Captured::default(), Captured::default());
    (
        Output::new(json, Box::new(out.clone()), Box::new(err.clone())),
        out,
        err,
    )
}

#[test]
fn a_notice_goes_to_stdout_for_a_person_and_stderr_under_json() {
    let (mut human, human_out, _) = output(false);
    let (mut json, json_out, json_err) = output(true);

    human.notice("Waiting…");
    json.notice("Waiting…");

    assert_eq!(
        (human_out.text(), json_out.text(), json_err.text()),
        (
            "Waiting…\n".to_owned(),
            String::new(),
            "Waiting…\n".to_owned()
        )
    );
}

#[test]
fn an_error_without_a_tag_is_a_cli_error_under_json() {
    let (mut json, _, err) = output(true);

    json.error(&CliError::new("No organization selected."));

    assert_eq!(
        err.text(),
        "{\"_tag\":\"CliError\",\"message\":\"No organization selected.\"}\n"
    );
}

#[test]
fn writes_to_the_process_streams() {
    let mut stdio = Output::stdio(false);

    stdio.error(&CliError::new("written to stderr by the test"));
}
