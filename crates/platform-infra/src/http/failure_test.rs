use axum::response::IntoResponse;
use kernel::ddd::PersistenceUnavailable;
use kernel::ports::{AppAuthz, ResourceNotFound};
use omni_authz::AuthzError;
use omni_cqrs::{Defect, Failure};
use pretty_assertions::assert_eq;

use crate::http::{HttpFailure, IntoHttpFailure};

type ScopedError = AuthzError<AppAuthz, ResourceNotFound>;

fn status_and_tag(failure: &HttpFailure) -> (u16, Option<&'static str>) {
    match *failure {
        HttpFailure::Declared { status, tag, .. } => (status, Some(tag)),
        HttpFailure::Decode(_) => (400, None),
        HttpFailure::Defect(_) => (500, None),
    }
}

#[test]
fn a_check_whose_store_is_down_answers_503() {
    let error: ScopedError =
        AuthzError::CheckFailure(Failure::Expected(PersistenceUnavailable::new("down")));

    assert_eq!(
        status_and_tag(&error.into_http_failure()),
        (503, Some("ServiceUnavailable"))
    );
}

#[tokio::test]
async fn a_check_whose_lookup_died_answers_an_empty_500() {
    let error: ScopedError = AuthzError::CheckFailure(Failure::Defect(Defect::msg("boom")));

    let response = error.into_http_failure().into_response();

    assert_eq!(response.status().as_u16(), 500);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    assert!(body.is_empty());
}

#[test]
fn every_failure_source_converts_to_its_answer() {
    let decode = contracts::decode::DecodeFailure::UnsupportedMediaType {
        media_type: "text/xml".to_owned(),
    };

    assert_eq!(
        status_and_tag(&HttpFailure::from(Defect::msg("boom")).into_http_failure()),
        (500, None)
    );
    assert_eq!(
        status_and_tag(&Defect::msg("boom").into_http_failure()),
        (500, None)
    );
    assert_eq!(
        status_and_tag(&decode.clone().into_http_failure()),
        (400, None)
    );
    assert_eq!(status_and_tag(&HttpFailure::from(decode)), (400, None));
    assert_eq!(
        status_and_tag(&ResourceNotFound::new("gone").into_http_failure()),
        (404, Some("NotFound"))
    );
    assert_eq!(
        status_and_tag(
            &Failure::<ResourceNotFound>::Expected(ResourceNotFound::new("gone"))
                .into_http_failure()
        ),
        (404, Some("NotFound"))
    );
}
