use pretty_assertions::assert_eq;

use crate::testing::{FakeServer, ORG, Session, ok};

#[tokio::test]
async fn sets_the_default_organization() {
    let session = Session::new(FakeServer::new());

    let ran = session.run(&["config", "set-org", ORG]).await;

    assert_eq!(ran, ok(&format!("Default organization set to {ORG}.\n")));
    assert_eq!(
        session
            .context
            .credentials
            .default_org()
            .map(|org| org.to_string()),
        Some(ORG.to_owned())
    );
}

#[tokio::test]
async fn json_prints_the_organization_it_set() {
    let session = Session::new(FakeServer::new());

    assert_eq!(
        session.run(&["--json", "config", "set-org", ORG]).await,
        ok(&format!("{{\n  \"defaultOrgId\": \"{ORG}\"\n}}\n"))
    );
}
