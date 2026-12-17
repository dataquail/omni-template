# ADR-0045: The runtime facade, and a native host beside the Worker

- Status: Accepted
- Date: 2026-12-16
- Amends: ADR-0043 (the Worker stops being the only host).
- Amended: 2026-12-17 by [ADR-0048](0048-omni-kit.md) — the `runtime` crate is omni-kit's
  `omni-runtime` (with Hyperdrive in `omni-workers` and the Postgres queue and scheduler in
  `omni-native`); the library half of this decision is
  [omni-kit ADR-0004](https://github.com/dataquail/omni-kit/blob/main/docs/adr/0004-host-seams.md).
  `target-cfg-only-in-runtime` now admits `platform-worker` alone. The native host below is
  unchanged.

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

### The native host

- **`platform-native` builds one binary, `omni-server`**, on a current-thread tokio runtime. It
  builds the application once through `app::build_application` — the composition the Worker and
  `test-support` use — and serves its router with axum, plus a `/healthz` the Worker has no need
  for. One shutdown signal (SIGINT or SIGTERM) stops accepting requests, stops the consumer and
  the crons, and drains background work before the process exits.
- **The queue is a table.** `PostgresDomainEventQueueLive` writes relayed envelopes to
  `platform.event_queue` (one row per envelope and handler, so a resend is a no-op); the consumer
  claims a batch of ten with `FOR UPDATE SKIP LOCKED` under a five-minute lease and hands it to the
  same `consume_domain_events` the Worker's `queue` handler runs. Acked rows are deleted, retried
  rows wait out the same backoff, and a message past ten retries is dead-lettered in place
  (`dead_lettered_at`) and reported to `UnhandledFailures`, as the Worker's dead-letter queue is.
  A batch that comes back full is followed at once; an empty one waits a second.
- **The crons run in-process** on the Worker's periods (outbox sweep every minute, session purge
  hourly), each run delaying the next instead of overlapping it.
- **Identity stays the Better Auth Worker.** The native binary is an OIDC relying party like the
  Worker and points `IDENTITY_*` at the identity Worker over HTTPS. The alternative — hosting
  Better Auth on Node beside the binary, or writing an issuer in Rust — would put a second
  runtime on the VM or a security-critical component in the template, and neither is needed while
  the identity Worker runs on Cloudflare's free tier. Revisit if a deployment must have no
  Cloudflare dependency at all.
- **A `release-native` profile** (thin LTO, one codegen unit, stripped) builds the shipped binary;
  `release` stays as `worker-build` expects it. The image is a multi-stage build onto
  `distroless/cc-debian12:nonroot` with `omni-server` and `migrate`.

## Consequences

- A native host is a composition root over `runtime`'s process implementations; it adds no
  branch anywhere else.
- Measured on an Apple M-series laptop against a local Postgres: the stripped binary is 12.3 MB,
  it idles at 10.6 MB RSS and peaks at 18.7 MB under 10 concurrent clients; an authenticated read
  (`/auth/me` with a bearer token: token lookup plus user read) answers at p50 0.62 ms / p99 1.59 ms
  at 15.5k requests/s. A small-VM measurement and a comparison with the Node server are still to
  be made.
- A host-specific bug has one crate to look in, and a review can tell from `deny.toml` and the
  xtask rule that no other crate grew one.
