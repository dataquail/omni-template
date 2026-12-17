//! The shared read-model kernel: one struct per table, decoded by column name.

mod auth;
mod billing;
mod organization;
mod platform;
mod todos;
mod users;
mod wallets;

pub use auth::{ApiTokenRow, AuthIdentityRow, DeviceGrantRow, SessionRow};
pub use billing::{SubscriptionRow, WebhookEventRow};
pub use omni_postgres::EventOutboxRow;
pub use organization::{InvitationRow, MembershipRow, OrganizationRoleRow, OrganizationRow};
pub use platform::PlatformRoleRow;
pub use todos::TodoRow;
pub use users::UserRow;
pub use wallets::WalletRow;
