# `xtask`

The repository's Rust task runner, invoked as `cargo xtask <command>`. The architecture of the
workspace is goodbones' to hold, not the xtask's (ADR-0050).

- `cargo xtask coverage` (`pnpm coverage:rust`) runs the unit and integration suites under one cargo-llvm-cov
  instrumentation and holds the merged report to the floors in `/coverage-rust.toml`; it needs `DATABASE_URL_TEST`
  (`cargo install --locked cargo-llvm-cov`, `rustup component add llvm-tools-preview`).
- `cargo xtask mutants` (`pnpm mutants:rust`) runs cargo-mutants and holds the caught ratio to the floor in
  `/mutants-rust.toml` (ADR-0046); `--in-diff <file>` judges one change.
- `cargo xtask new <command|query> <module> <name>` scaffolds a use case and registers it wherever its group is
  enumerated (ADR-0046).
- `cargo xtask deny-probes` (`pnpm lint:deny-probes`) plants dependencies that `/deny.toml` bans, one at a time, in
  a copy of the workspace under `target/`, and fails if cargo-deny does not refuse each
  (`cargo install --locked cargo-deny`).
