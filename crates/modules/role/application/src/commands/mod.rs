pub mod grant_role;
pub mod revoke_role;

omni_cqrs::command_group! {
    pub struct RoleCommandGroup;
    pub struct RoleCommandHandlers {
        grant_role: grant_role::command::GrantRoleCommand,
        revoke_role: revoke_role::command::RevokeRoleCommand,
    }
}
