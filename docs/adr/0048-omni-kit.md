# ADR-0048: The patterns live in omni-kit, consumed by git tag

- Status: Accepted
- Date: 2026-12-17
- Supersedes the in-tree homes named by: ADR-0006, ADR-0007, ADR-0021 (now pointers) and the
  `runtime` crate of ADR-0045.

## Context and Problem Statement

The template is an owned starter: every project made from it copies it (ADR-0044). Its patterns —
the typed bus, the unit of work, the authorization DSL, the Postgres outbox, the host seams —
were `crates/libs/*`, `crates/runtime` and the generic halves of `database`, `kernel` and
`platform-infra`. Copied into each project they would drift apart, and a fix would have to be
made once per project.

## Decision

- **The patterns are [dataquail/omni-kit](https://github.com/dataquail/omni-kit)**, a public
  repository of crates versioned together: `omni-cqrs(-core)`, `omni-unit-of-work(-core)`,
  `omni-authz`, `omni-ddd`, `omni-postgres`, `omni-runtime`, `omni-native`, `omni-workers`,
  `omni-testing`. Its ADR-0005 records what moved where and each deviation from the plan.
- **The template depends on them by git tag** in `[workspace.dependencies]`
  (`git = "https://github.com/dataquail/omni-kit", tag = "v0.1.0"`). Nothing is published to
  crates.io; omni-kit runs cargo-semver-checks against its previous tag. A bump is one edit to
  the root `Cargo.toml` (every crate takes the same tag) and a `cargo update`.
- **Application code names the pattern crates directly** — `omni_cqrs::`, `omni_unit_of_work::`,
  `omni_authz::`, `omni_runtime::` — since a path is what an architecture rule reads.
  `crates/runtime` and `crates/libs/` are gone.
- **`database`, `kernel` and `platform-infra` stay as this application's faces** over omni-kit:
  `database` re-exports omni-postgres and adds the read-model rows and the migrations (history
  table `effect_sql_migrations`, as before); `kernel` re-exports omni-ddd's vocabulary beside the
  application's own ids, actions and authz host types; `platform-infra` re-exports the transaction
  driver, the outbox and the host seams it always offered. Call sites did not change paths.
- **The architecture rules guard the same boundaries under the new names.** A crate kind's
  allowlist grants omni-kit crates as external dependencies by name (a domain may not take
  `omni-cqrs`, an application may), every `[[uses]]` rule that named `cqrs::`, `unit_of_work::`
  or `authz::` names `omni_cqrs::`, `omni_unit_of_work::`, `omni_authz::`, and `deny.toml`'s
  wrappers name the omni-kit crate that now wraps each driver (`tokio-postgres` and `deadpool`
  behind `omni-postgres`, `worker` behind `omni-runtime` and `omni-workers`). The `lib-*` kinds
  and the `runtime` kind left with their crates; omni-kit's own CI (clippy, nextest, coverage
  floors, cargo-deny, semver) holds the crates themselves. The xtask fixture stands
  `vendor/omni-*` stubs in for them.

## Consequences

- A pattern fix is an omni-kit release and a tag bump here; the template's tests are its
  consumer tests.
- The template's coverage and mutation numbers no longer include the library code: they measure
  the application. omni-kit's floors started above the template's (92 / 88 / 93 against
  91 / 87 / 88).
- The rules can no longer see inside the pattern crates. What they could check there —
  `cqrs` naming no kernel, `cqrs-core` taking no runtime — is now held by omni-kit's own crate
  graph and its `deny.toml`.
