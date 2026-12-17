pub mod create_wallet;

omni_cqrs::command_group! {
    pub struct WalletCommandGroup;
    pub struct WalletCommandHandlers {
        create_wallet: create_wallet::command::CreateWalletCommand,
    }
}
