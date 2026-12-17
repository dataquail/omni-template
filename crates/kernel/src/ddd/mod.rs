//! The domain-safe part: every item here is free of any runtime, so a domain crate may name it.
//! All but the ids is omni-ddd's.

pub mod ids;

pub use ids::{InvitationId, OrganizationId, UserId};
pub use omni_ddd::{
    Criteria, Defect, DefectMessage, DomainEvent, Event, Failure, Field, Nullable,
    PersistenceUnavailable, Scalar, ScalarValue, Spec, Specification,
};

#[cfg(test)]
mod ids_test;
