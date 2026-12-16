# omni-template roadmap

Status: **active** (started 2026-12-16). This is the plan the repo is carried forward against.
Each phase lands as one or more PRs; a phase is done when its exit criteria hold and `pnpm check:all` is green.

## Goal

An owned, one-size-fits-most starter: a Rust modular monolith (DDD, CQRS, hexagonal) that a
software factory can extend without a human reading every change. The human entry point is the
command and query handlers. It must run on a small VM as one native binary, with Cloudflare
Workers kept as a second host. Dependencies stay few and standard; the patterns live in a library
this org owns (`dataquail/omni-kit`), not in the template.

## Where it starts

The tree of `dataquail/functional-domain-driven-hexagon` PR #231 (`b6a589e`), imported with fresh
history: the Rust server workspace (`crates/`, `xtask/`) plus the TypeScript surfaces it still
serves (`packages/web`, `components`, `contracts`, `cli`, `mcp`, `api-client`, `identity`,
`acceptance`, `infra`, `test-drivers`). `docs/rust-rewrite/PLAN.md` and ADRs 0041–0043 record
how the rewrite was done.

Baseline measurements (macOS, 12 cores, Rust 1.100.1, dev profile, 2026-12-16):

| Measure                                              | Value        |
| ---------------------------------------------------- | ------------ |
| Cold `cargo build --workspace --all-targets`         | 37s, 4.1 GB  |
| Edit a handler → `cargo check` / `cargo build`       | 1.7s / 5.6s  |
| Edit `kernel` or `libs/cqrs` → check / build         | 3.3s / 10s   |
| Unit suite: `cargo test` / `cargo nextest` (warm)    | 6.7s / 2.9s  |
| Edit a handler → unit suite: `cargo test` / nextest  | 19.8s / 8.3s |
| New worktree, sccache warm (incremental / off)       | 22s / 12.5s  |
| First `-p` build of 3 crates after a workspace build | 21s          |

## Phase 0 — Import (done)

- [x] `dataquail/omni-template` created, public, fresh history.
- [x] Deploy, Preview and Kill switch workflows disabled: they address the old repo's Cloudflare
      and Neon resources until Phase 1 renames the stack.
- [x] CI, CodeQL, E2E and Integration green on the import (after a serde_json advisory bump, #7).
- [x] PR #231 closed and its branch deleted in the old repo, pointing here.

## Phase 1 — Make it its own repo

- Rename the Alchemy stack (`"hexagon"` in `packages/infra/alchemy.run.ts`) and every stage,
  Worker, queue and database name derived from it, so a deploy can never touch the old repo's
  resources. Then re-enable the deploy workflows behind this repo's own secrets.
- README and `CLAUDE.md` describe omni-template, not the hexagon port. ADRs keep their numbers;
  a new ADR-0044 records the move and this roadmap.
- Remove what only made sense mid-rewrite (`docs/rust-rewrite/workers-spike-report.md` moves to
  ADR-0043's references; `PLAN.md` stays as history).

Exit: a stage deploys from this repo to resources named for it; nothing references the old stack.

## Phase 2 — Build and test loop

- `cargo-nextest` is the only test runner; `doctest = false` across the workspace (no crate
  carries doctests). `pnpm test:rust` and `test:integration:rust` call nextest.
- **Always `--workspace`.** Agents and scripts build the whole workspace and narrow at run time
  (`cargo nextest run --workspace -E 'package(x)'`), so features never diverge between builds.
  Stated in `CLAUDE.md` and `.claude/rules/`, and the `xtask` commands use it.
- **`*-testing` crates replace `testing` features** on `kernel`, `cqrs`, `unit-of-work`,
  `platform-infra` and the modules, removing the remaining first-party feature divergence.
  hakari is not adopted.
- **sccache**: documented for local worktrees (incremental on); CI uses sccache with the GitHub
  Actions cache and `CARGO_INCREMENTAL=0`.
- **Parallel integration tests**: each test gets its own Postgres schema set (or database) instead
  of a shared database truncated between tests, so nextest runs them concurrently. Until then
  they run in a nextest test-group with `max-threads = 1`.
- Re-measure the baseline table above and record the result here.

Exit: the edit-a-handler → unit-suite loop is under 10s; the integration suite runs in parallel;
CI's Rust job time is recorded before and after.

## Phase 3 — Native host and runtime facade

- A `runtime` crate owns every host difference: spawn, `wait_until`, clock, randomness, the
  outbound HTTP client (reqwest natively, `fetch` in a Worker) and database connection
  acquisition. Every `cfg(target_arch = "wasm32")` moves into it; an `xtask arch` rule refuses one
  anywhere else.
- `platform-native`: one binary on a current-thread Tokio runtime. Axum server, the connection
  pool, the outbox relay and consumer over a Postgres-backed queue (`FOR UPDATE SKIP LOCKED`),
  dead-lettering after the same retry budget as the Worker, and the crons on an in-process
  scheduler. This becomes the primary host; `platform-worker` stays as the second.
- A container image and a small-VM deploy target beside the Cloudflare stack.
- Measure idle and loaded RSS, binary size and p50/p99 latency on a small VM, against the Node
  server's numbers from before the rewrite.

Open: the identity Worker (Better Auth, TypeScript) still needs a Worker or Node host. Whether
the native target needs its own identity provider is decided in this phase, not assumed.

Exit: `pnpm test:acceptance` passes against the native binary as well as the Workers stack.

## Phase 4 — Client crate, CLI and MCP in Rust

- A `client` crate: a typed `Client` with two transports — in-process (the buses directly,
  for local-first use with an embedded database) and HTTP (built from `contracts`).
- `cli`: clap (derive), device-flow sign-in through `openidconnect`, credentials in the OS
  keychain (`keyring`), `--json` output.
- `mcp`: `rmcp` (official SDK), stdio and streamable HTTP, one tool per published command or
  query.
- Delete `packages/cli`, `packages/mcp` and `packages/api-client` once the Rust binaries pass the
  same smoke and acceptance checks (`smoke:bins` moves to the Rust binaries).

Exit: the CLI and MCP server work against both transports; no TS CLI, MCP or api-client remains.

## Phase 5 — Factory safety rails

- `cargo-mutants` in CI over the domain and application crates, gated on a caught-mutant floor
  that ratchets like the coverage floors.
- `proptest` on every `root_ops` module's invariants.
- `xtask arch` rules for handler shape: one public handler per file, imports limited to the
  module's domain, ports and the bus, a size ceiling, no proc macros in the handler tier.
- `cargo xtask new {module|command|query|endpoint|event-handler}` generates a use case and every
  file parity demands (contract, handler, handler test, endpoint integration test), so the
  default path is the conforming one.

Exit: a scaffolded use case passes `check:all` before any logic is written; mutation and
property gates run in CI.

## Phase 6 — Extract `dataquail/omni-kit`

A public repo with the patterns as versioned crates; the template consumes them as ordinary
dependencies, as the TS stack consumes `@effect-server-utils/*`.

| Crate                         | From                                                                                                                                             |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| `omni-cqrs`, `omni-cqrs-core` | `crates/libs/cqrs`, `cqrs-core` (OpenTelemetry behind a feature)                                                                                 |
| `omni-unit-of-work`, `-core`  | `crates/libs/unit-of-work`, `-core` (`durable` behind a feature)                                                                                 |
| `omni-authz`                  | `crates/libs/authz`                                                                                                                              |
| `omni-ddd`                    | `kernel/ddd` (specification, ids), clock/crypto/mailer ports, fakes                                                                              |
| `omni-postgres`               | transaction driver, outbox transport, delivery ledger, sweeper, consumer, migrator, decode, params, error translation — table names configurable |
| `omni-runtime`                | Phase 3's runtime facade                                                                                                                         |
| `omni-workers`                | Cloudflare Queue batches, execution context, wasm connection hand-off, email binding                                                             |
| `omni-native`                 | Phase 3's Postgres queue and scheduler                                                                                                           |
| `omni-testing`                | in-memory HTTP harness, per-test database, `TestClock`, serializability checks                                                                   |

- `cargo-semver-checks` in CI; native `async fn` in traits where no `dyn` is needed.
- Whether to publish to crates.io or consume by git tag is decided at the start of the phase.
- ADRs 0006, 0007 and 0021 move with the crates; the template keeps a pointer.

Exit: `crates/libs/` is gone; the template depends on `omni-kit` crates by version and
`check:all` is green.

## Later, separate efforts

- **Architecture tooling (goodbones for Rust).** Decide between keeping `xtask arch`, porting
  goodbones to Rust, or adopting native and third-party tooling (crate graph, `cargo deny`,
  clippy, dylint custom lints, cargo-pup) — judged on whether it covers everything goodbones
  enforces, including probes and ratchets.
- **Schema crate.** One declaration per message projecting to serde, golden fixtures, clap
  arguments, MCP tool schemas and TypeScript types; replaces the hand-written contract decoders.
- **UI surfaces.** Framework-agnostic ViewModels in Rust, GPUI for desktop, Leptos (or keeping
  SvelteKit) for the web; UniFFI for mobile.
- **Revisit Laravel Rust at 1.0** for its container, queues and workflows, if it gains a wasm or
  injectable-runtime story.
