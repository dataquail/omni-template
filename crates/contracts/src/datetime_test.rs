use pretty_assertions::assert_eq;
use time::OffsetDateTime;

use crate::datetime::DateTimeUtc;

#[test]
fn an_instant_round_trips_through_unix_millis_at_millisecond_precision() {
    let instant = DateTimeUtc::from(
        OffsetDateTime::from_unix_timestamp_nanos(1_700_000_000_123_456_789).unwrap(),
    );

    assert_eq!(instant.unix_millis(), 1_700_000_000_123);
    assert_eq!(
        DateTimeUtc::from_unix_millis(instant.unix_millis()),
        Some(instant)
    );
    assert_eq!(instant.into_inner().nanosecond(), 123_000_000);
}

#[test]
fn now_is_truncated_to_milliseconds() {
    assert_eq!(DateTimeUtc::now().into_inner().nanosecond() % 1_000_000, 0);
}
