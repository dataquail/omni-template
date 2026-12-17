//! The slice of the composition root every root shares (`cqrs-runtime.ts`): omni-postgres's.

pub use omni_postgres::cqrs_runtime::{CqrsRuntime, CqrsRuntimeOptions, EventQueue};
