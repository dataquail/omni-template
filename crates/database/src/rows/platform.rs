use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformRoleRow {
    pub user_id: Uuid,
    pub role: String,
    pub granted_at: OffsetDateTime,
}

crate::impl_from_row!(PlatformRoleRow {
    user_id,
    role,
    granted_at
});
