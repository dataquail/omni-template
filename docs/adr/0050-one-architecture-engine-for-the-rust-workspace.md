# ADR-0050: One architecture engine for the Rust workspace

- Status: Accepted
- Date: 2026-12-30
- Supersedes in part: ADR-0042 (its xtask engine, `crates/architecture.toml` and the fixture workspace)
- Amends: ADR-0049

## Context and Problem Statement

ADR-0042 wrote an architecture engine into `xtask`, because goodbones could not read Rust. goodbones
0.5.0 can. ADR-0049 stated every rule again in `crates/architecture.yaml` and ran both engines, until
they were shown to give the same verdicts. While both ran, a rule had to be changed in two files and
two languages of patterns.

They agree. Each of the 138 rules' own probes and the 90 verdicts of the named cases were planted on
disk in a copy of the real tree and judged by both: 228 of 228 are the same
([the table](https://github.com/dataquail/omni-template/pull/48#issuecomment-8224420150)). The
places where the engines are known to differ are listed, and accepted, in
[goodbones#346](https://github.com/dataquail/goodbones/issues/346).

## Decision

- **goodbones alone holds the Rust architecture**, from `crates/architecture.yaml`, with its
  expectations in `crates/architecture.test.yaml`. `cargo xtask arch`, `arch-probes`, `arch-facts`,
  `crates/architecture.toml` and `xtask/fixtures/` are deleted. `pnpm architecture:facts:rust` answers
  what `arch-facts` did.
- **What ADR-0042 decided about the rules stands**: the crate graph first, then a manifest of rules
  with didactic messages, each proved by a planted violation, with cargo-deny and clippy beside it.
- **`cargo xtask deny-probes` keeps the proof of `deny.toml`'s bans.** goodbones does not read that
  file, and cargo-deny does not report a ban that has stopped matching. It plants one dependency at a
  time in a copy of the real workspace, so there is no fixture to keep. The ban must name the planted
  crate, and a dependency the crate already has is an error, not a pass.
- **`coverage`, `mutants` and `new` stay in the xtask**, unchanged. Its dependencies are `serde`,
  `serde_json` and `toml`.
- **`lint:deny` and `lint:deny-probes` replace `lint:rust-architecture` and `lint:rust-probes`**, whose
  names would no longer say what they run.

## Consequences

- A rule is changed in one file, with its expectation.
- The scaffold's unit test no longer judges what `new` writes against the architecture; it pins which
  files are written. CI's scaffold step runs `pnpm lint:architecture:rust` over a scaffolded command
  and query, beside clippy and the unit suite.
- The engine is no longer source here. A gap in it is an issue in goodbones, and an upgrade is checked
  by `lint:edges:rust`.
- `lint:edges:rust` plants on the real `todos` module, so a project that removes `todos` moves the
  expectations to a module of its own, and the cases of `deny-probes` with them.
