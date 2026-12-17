//! Deterministic stand-ins for the clock and randomness ports, behind the `testing` feature.

#[cfg(feature = "application")]
pub use omni_ddd::testing::MailerFake;
pub use omni_ddd::testing::{CryptoFake, FixedClock};
