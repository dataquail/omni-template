# ADR-0045: The runtime facade, and a native host beside the Worker

- Status: Accepted (the runtime facade); the native host is decided in a later revision of this ADR
- Date: 2026-12-16
- Amends: ADR-0043 (the Worker stops being the only host).

## Context and Problem Statement

The template must run as one native binary on a small VM as well as on Cloudflare Workers
(ADR-0044). Before this change the difference between the two hosts was spread over three
crates: `database` (how a connection is opened), `unit-of-work` (how after-commit reactions are
detached) and `platform-infra` (clock, randomness, outbound HTTP, background work), each with its
own `cfg(target_arch = "wasm32")` branches. Every new host would have meant another pass through
all of them, and nothing stopped a fourth crate from growing a branch of its own.

## Decision

- **A `runtime` crate owns every host difference**: background work that outlives a response
  (`ExecutionContext`, `detached`), the system clock and randomness behind the kernel's `Clock`
  and `Crypto` ports, outbound HTTP (`ReqwestHttpClient` in a process, `FetchHttpClient` in a
  Worker, both behind `HttpClient`), and database connection acquisition (`connect_database`:
  a pool over tokio's sockets, or a socket to Hyperdrive). `platform-infra` re-exports the seams
  it always offered, so callers did not change.
- **`cfg(target_arch)` appears only in `runtime` and `platform-worker`.** The xtask's
  `target-cfg-only-in-runtime` rule refuses it in any other crate's Rust tokens or Cargo.toml
  `[target.'cfg(..)']` tables, with a probe.
- **The libraries take the seam instead of a cfg.** `unit-of-work` keeps no host knowledge: a
  host that can detach work hands `UnitOfWork::run_after_commit_with` a runner, and without one
  the reactions run inline. That keeps `crates/libs/*` free of the runtime crate, which they
  must be to move into omni-kit (Phase 6).
- **`database` takes a `Connect`.** Its pool is `deadpool`'s generic pool over clients a
  `Connect` opens; the `sockets` feature opens them over tokio with rustls, and without it the
  host hands one in. `deadpool-postgres` is gone, and `deny.toml` bans `deadpool` outside
  `database` in its place.
- `runtime` names `database` and the kernel and nothing above them, so every crate from
  `platform-infra` up can lean on it. `deny.toml` lists it among the wrappers allowed to name
  `worker`, `reqwest`, `tokio-postgres` and (in tests) `axum`.

## Consequences

- A native host is a composition root over `runtime`'s process implementations; it adds no
  branch anywhere else.
- A host-specific bug has one crate to look in, and a review can tell from `deny.toml` and the
  xtask rule that no other crate grew one.
