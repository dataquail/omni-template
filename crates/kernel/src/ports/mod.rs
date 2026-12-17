//! The application tier's ports. `clock` and `crypto` are domain-safe (pure traits); the event-bus
//! alias needs the `application` feature, which no domain crate enables.

pub mod actions;
#[cfg(feature = "application")]
pub mod authz;
#[cfg(feature = "application")]
pub mod event_bus;

pub use actions::Action;
#[cfg(feature = "application")]
pub use authz::{AppAuthz, CurrentUser, Forbidden, HasPermissions, ResourceNotFound};
#[cfg(feature = "application")]
pub use event_bus::DomainEventBus;
pub use omni_ddd::{Clock, Crypto};
#[cfg(feature = "application")]
pub use omni_ddd::{MailDeliveryError, MailMessage, Mailer};

#[cfg(test)]
mod actions_test;
#[cfg(test)]
#[cfg(feature = "application")]
mod authz_test;
