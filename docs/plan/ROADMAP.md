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

- [x] `cargo-nextest` is the only test runner (`check:rust`, `test:integration:rust`, and
      coverage through `cargo llvm-cov nextest`). Doctests do not run.
- [x] **Always `--workspace --all-features`.** Every gate and the `cargo c` / `cargo t` aliases
      build the same package and feature set, and runs narrow with a nextest filter, never `-p`.
      That removes the feature divergence the `*-testing` crates were meant to remove, so the
      split into `*-testing` crates moves to Phase 6, where the testing kit becomes
      `omni-testing` anyway. hakari is not adopted.
- [x] **sccache**: CI compiles through it (GitHub Actions cache, `CARGO_INCREMENTAL=0`) beside
      rust-cache; local use is documented in `docs/dev-setup.md`.
- [x] **Parallel integration tests.** A schema per test is impossible (module SQL names its
      schema), and a database cloned per test is no faster: Postgres serialises
      `CREATE DATABASE` (about 86 ms each). Instead each run migrates one template and test
      processes claim slots from a pool of clones with a session advisory lock.

Measured (same machine as the baseline, 2026-12-16):

| Measure                      | Before (serial, shared DB) | After (nextest, slots) |
| ---------------------------- | -------------------------- | ---------------------- |
| Integration suite, 294 tests | 23s                        | 3.0s                   |
| Unit suite, 790 tests (warm) | 6.7s                       | 2.9s                   |
| Edit a handler → unit suite  | 19.8s                      | 8.3s                   |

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

Status (ADR-0045):

- [x] `runtime` crate; `cfg(target_arch)` only there and in `platform-worker`
      (`target-cfg-only-in-runtime`); `unit-of-work` takes an after-commit runner instead of a
      cfg; `database` pools over a host-supplied `Connect` (`deadpool`, not `deadpool-postgres`).
- [x] `platform-native` (`omni-server`): one current-thread process, axum, `platform.event_queue`
      with `SKIP LOCKED` claims, Worker-equal retry/dead-letter budget, in-process crons, graceful
      shutdown. Identity stays the Better Auth Worker (decided in ADR-0045).
- [x] Container image (distroless, non-root) built and smoke-tested in CI; `docs/deploy-native.md`.
- [x] Measured on an M-series laptop, local Postgres: binary 12.3 MB stripped (`migrate`
      2.8 MB); RSS 10.6 MB idle, 18.7 MB peak at 10 concurrent clients; authenticated `/auth/me`
      p50 0.62 ms / p99 1.59 ms at 15.5k req/s (p50 0.15 ms / p99 0.21 ms one at a time);
      SIGTERM to exit 0.09 s.
- [ ] Measure on a small VM, and against the Node server (no recorded baseline exists).
- [ ] `pnpm test:acceptance` against the native binary: needs the web and identity Workers
      pointed at it; the Workers stack's acceptance is unchanged.

Open: the identity Worker (Better Auth, TypeScript) still needs a Worker or Node host. Whether
the native target needs its own identity provider is decided in this phase, not assumed.

Exit: `pnpm test:acceptance` passes against the native binary as well as the Workers stack.

## Phase 4 — Client crate, CLI and MCP in Rust (done, ADR-0047)

- [x] A `client` crate: the typed client of the CLI surface over `runtime`'s `HttpClient`, so
      both transports are one seam. HTTP is reqwest; in-process is `platform-native`'s
      `InProcessHttpClient`, which composes the application once (`compose_in_process`) and
      answers each request through the production router in memory. Authentication,
      authorization and the contract error mapping are therefore the production ones, not the
      buses called directly.
- [x] `cli` (`org`): clap derive and the TS command surface: `auth login`, `auth status`,
      `auth logout`, `orgs list`, `todos list|create|complete|remove`, `config set-org`, plus
      `--json`, `--transport http | in-process`. Device-flow sign-in speaks the server's own
      `cliAuth` grant (the TS CLI's wire), not `openidconnect`: the server is the CLI's
      authority and issues the `pat_` token; the OIDC issuer is never the CLI's peer.
      Credentials live in the OS keychain (`keyring`, a mock store in tests, opened lazily);
      `APP_API_TOKEN` wins over it; the default org sits in `config.json`.
- [x] `mcp` (`org-mcp`): `rmcp`, stdio and streamable HTTP (`--http <addr>`, `/mcp`); the five
      tools of the TS server, one per CLI endpoint; expected failures are `isError` results.
- [x] `packages/cli`, `packages/mcp` and `packages/api-client` deleted; `smoke:bins` and the
      "CLI and MCP binaries" CI job build and run the Rust binaries. The Playwright acceptance
      suite never exercised the CLI, so no acceptance check moved.
- [x] Verified by hand against a migrated Postgres: `org` and `org-mcp` (stdio and streamable
      HTTP) over the HTTP transport to `omni-server` and over the in-process transport.
- [ ] An embedded database for local-first use. The in-process transport takes `DATABASE_URL`
      to a running Postgres; nothing embeds one.
- [ ] Device approval end to end: covered by tests up to the pending grant, since approving one
      needs a web session from the identity Worker.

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

Status (ADR-0046):

- [x] `proptest` invariants in all 12 `root_ops_test.rs` (52 properties).
- [x] Handler shape: `handler-size-ceiling` (120), `handler-attributes`, `handler-imports`,
      `query-handler-imports`; every handler on main passes without an exemption.
- [x] Mutation gate: `cargo xtask mutants`, `--in-diff` on pull requests, weekly full run.
      Measured locally: 78% before the property tests, 81% after (133 caught, 31 missed, 521
      unviable, 7 min); floor 81. A third of the missed are `Display`/`as_str` on ids and value
      objects, and boundary comparisons in expiry guards.
- [x] `cargo xtask new <command|query> <module> <name>`, proven by an xtask test (every
      architecture rule over the real tree plus the scaffold) and a CI step that scaffolds and runs
      clippy, the unit suite and `xtask arch` on the result.
- [ ] Scaffolding for endpoints, event handlers and modules — next increment.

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
- Distribution: by git tag (`tag = "v0.1.0"`), not crates.io.
- ADRs 0006, 0007 and 0021 move with the crates; the template keeps a pointer.

Exit: `crates/libs/` is gone; the template depends on `omni-kit` crates by version and
`check:all` is green.

Status (ADR-0048; omni-kit's ADR-0005 records each deviation):

- [x] [dataquail/omni-kit](https://github.com/dataquail/omni-kit) v0.1.0: eleven crates, fresh
      history, MIT. Distributed by git tag, not crates.io; CI runs fmt, clippy (native with and
      without features, and wasm32), nextest with the integration tests against Postgres under
      coverage floors (92 / 88 / 93, above the template's 91 / 87 / 88), cargo-deny and
      cargo-semver-checks against the previous tag.
- [x] Carried ADRs 0006, 0007, 0021 and the library half of 0045 (omni-kit ADR-0001–0004); the
      template keeps pointers.
- [x] `crates/libs/` and `crates/runtime` deleted; `database`, `kernel` and `platform-infra` stay
      as re-exporting faces so call sites kept their paths; code names `omni_cqrs::` and its
      siblings directly.
- [x] `architecture.toml`, `deny.toml`, the xtask probes and the fixture workspace retargeted:
      every rule that guarded `crates/libs` guards the omni-kit names; `arch-probes` refuses 204
      and allows 41 with no vacant rule.
- Deviations: ports stay `#[async_trait]` (each is held as `dyn`); omni-runtime names no
  database (Hyperdrive is omni-workers', the socket pool omni-postgres's); `ExecutionContext`
  stays in omni-runtime; `CqrsRuntime` and the per-test database live in omni-postgres.

## Architecture tooling: one engine

- [x] goodbones reads Rust and holds the server's architecture from `crates/architecture.yaml`
      (ADR-0049). Its verdicts and the xtask's agreed on all 228 probes and cases.
- [x] The xtask's engine, its manifest and its fixture workspace are deleted (ADR-0050). `coverage`,
      `mutants` and `new` stay, with `deny-probes` for the bans of `deny.toml`.

## Later, separate efforts

- **Schema crate.** One declaration per message projecting to serde, golden fixtures, clap
  arguments, MCP tool schemas and TypeScript types; replaces the hand-written contract decoders.
- **UI surfaces.** Framework-agnostic ViewModels in Rust, GPUI for desktop, Leptos (or keeping
  SvelteKit) for the web; UniFFI for mobile.
- **Revisit Laravel Rust at 1.0** for its container, queues and workflows, if it gains a wasm or
  injectable-runtime story.
