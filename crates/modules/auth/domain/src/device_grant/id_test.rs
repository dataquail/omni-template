use kernel::ddd::{Scalar, ScalarValue};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::id::DeviceGrantId;

#[test]
fn an_id_parses_from_and_prints_as_a_hyphenated_uuid() {
    let raw = "6f1c0d1e-2a3b-4c5d-8e9f-0a1b2c3d4e5f";
    let id: DeviceGrantId = raw.parse().unwrap();

    assert_eq!(id.to_string(), raw);
    assert!("not-a-uuid".parse::<DeviceGrantId>().is_err());
}

#[test]
fn an_id_is_a_uuid_scalar_to_a_specification() {
    let id = DeviceGrantId::new(Uuid::nil());

    assert_eq!(id.to_scalar(), Scalar::Uuid(Uuid::nil()));
}
