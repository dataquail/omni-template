# ADR-0047: The client crate, and the CLI and MCP server in Rust

- Status: Accepted
- Date: 2026-12-17
- Supersedes: ADR-0005's TS clients (`@org/api-client`, `@org/cli`, `@org/mcp`); the `CliApi` wire it
  defines is unchanged.

## Context and Problem Statement

After the server moved to Rust (ADR-0041), the command-line client and the MCP server were the
last TypeScript that spoke the server's wire from outside a browser. They were a second copy of the
contracts' client (`HttpApiClient.make(CliApi)`) in a second language, and they could only reach a
running server. Phase 4 of the roadmap moves them to Rust over one typed client with two
transports: HTTP to a deployed server, and in-process for local-first use over a local database.

## Decision

### `client`: one typed client, two transports

- **`crates/client` is the typed `CliApi`.** `Client` has one method per endpoint
  (`device_start`, `device_token`, `list_my_organizations`, `list_todos`, `create_todo`,
  `complete_todo`, `remove_todo`). Each request is built from `contracts::endpoints` (method, path
  template, payload), so the client and the server read the same table. A non-2xx response with a
  `{"_tag", "message"}` body is `ClientError::Api`; one without (a defect's empty 500) is
  `Unexpected`; a transport failure is `Unreachable`.
- **Both transports are the runtime's `HttpClient` port** (ADR-0045). HTTP is `ReqwestHttpClient`.
  In-process is `platform_native::InProcessHttpClient`: the application composed by
  `compose_in_process` over `DATABASE_URL`, each request handed to its router with `oneshot`, no
  socket. The roadmap said "the buses directly"; calling the buses from the client would have meant
  the client naming every module's application crate and re-implementing each CLI endpoint's
  authentication, authorization (`HasPermissions`) and contract mapping. The router in memory is the
  same buses behind production's checks, and a `pat_` token authenticates identically on both
  transports. `client` therefore names only `contracts` and `runtime`; a tool that speaks HTTP does
  not compile the server.
- **The in-process host delivers its own events.** `compose_in_process` uses the in-process event
  queue (no consumer drains `platform.event_queue` for a CLI), and every in-process request drains
  the application's `ExecutionContext` before it answers, so a process that exits after one call
  loses no scheduled work. It reads the server's own configuration (`Config::from_env`): the
  in-process CLI is the server, minus the socket.
- **No embedded database.** The codebase is Postgres only; the in-process transport takes a
  `DATABASE_URL` (a local Postgres). Bundling one (`postgresql_embedded`, PGlite) is not done.

### Credentials

- **The token lives in the OS keychain**, through `keyring` 4 (`v1`: Keychain Services, the Windows
  Credential Manager, the Secret Service with `crypto-rust` — no openssl). `KeychainSecretStore`
  takes any keyring-core `CredentialStore`: `platform()` in the binaries, keyring-core's in-memory
  `mock::Store` under test, so no test and no CI job touches a real keychain. The binaries open it
  lazily (`LazySecretStore`): `--help` and a run with `APP_API_TOKEN` never touch it, and a host
  without one gets `UnavailableSecretStore`, whose error names `APP_API_TOKEN`.
- **`APP_API_TOKEN` wins** over the keychain, as it did in TS, so CI and MCP clients need neither a
  sign-in nor a keychain. `APP_API_URL` (default `http://localhost:3001`) selects the server.
- **The default organization is not a secret**: `config.json` in `$XDG_CONFIG_HOME/org-cli` (else
  `$HOME/.config/org-cli`). A missing or unparseable file is the empty settings.

### Sign-in

- **The device flow is the server's own `cliAuth` contract** (`POST /cli/device/start`, then poll
  `POST /cli/device/token` every `interval` seconds while it answers `DeviceAuthorizationPending`),
  the same wire the TS CLI spoke. The roadmap said "through `openidconnect`", but the identity
  Worker is an OIDC issuer for the web BFF only: it publishes no device-authorization endpoint, and
  the server accepts no issuer token as a bearer — it mints its own `pat_` tokens when the user
  approves the grant in the web app. `openidconnect` would have needed a second device flow on the
  issuer and a token exchange on the server for no gain.

### `cli` and `mcp`

- **`cli`** (bin `org`): clap derive; `auth login [--with-token]`, `auth status`, `auth logout`,
  `orgs list`, `todos list|create|complete|remove [--org]`, `config set-org` — the TS command
  surface. `--json` prints the contract value instead of the human line. `--transport http|in-process`
  (or `APP_TRANSPORT`) picks the transport.
- **`mcp`** (bin `org-mcp`): `rmcp`, the official SDK. stdio by default, streamable HTTP at `/mcp`
  with `--http <addr>`. One tool per CLI endpoint a session can call with a token:
  `list_organizations`, `list_todos`, `create_todo`, `complete_todo`, `remove_todo` — the TS tool
  surface. An expected failure is a tool result with `isError: true`, not a protocol error.
- Both are thin: the logic is a library tested against a fake transport, and `src/bin/` only reads
  the environment and picks the transport.

## Consequences

- `packages/api-client`, `packages/cli` and `packages/mcp` are deleted; `pnpm smoke:bins` and the
  "CLI and MCP binaries" CI job build and run the Rust binaries.
  Their lint probes and edge rows moved to `@org/identity` and `@org/infra`; `CliApi.ts` stays in
  `@org/contracts` as the wire the golden fixtures pin, an orphan entry for that reason.
- A new CLI endpoint is a row in `contracts::endpoints`, a `Client` method, a command and a tool.
- `platform-native` gains `async-trait` and `tower` (the in-memory router), and `client` is a new
  crate kind in `crates/architecture.toml` that may not name the application.
- The in-process transport needs the server's environment (`DATABASE_URL`, the identity and Stripe
  settings `Config` requires) even though the CLI paths reach neither.
