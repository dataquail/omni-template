# ADR-0046: Factory safety rails

- Status: Accepted
- Date: 2026-12-16
- Amends: ADR-0042 (three handler-shape rules join the manifest).

## Context and Problem Statement

The template is extended by a software factory whose output is read at the handlers, if at all
(ADR-0044). Line coverage says a test ran a line, not that it would notice the line changing; the
architecture rules say where a file may live and what it may import, not how much a handler may
do; and every new use case is written by hand from a neighbour, so the conforming path is only as
likely as the neighbour it was copied from. Each gap lets a factory change pass review that a
reader would have refused.

## Decision

- **Mutation gate.** `cargo xtask mutants` runs cargo-mutants (pinned in CI) over
  `crates/modules/*/{domain,application}` — queries excluded, their tests need a database — with
  nextest over the unit suite, and holds caught / (caught + missed + timeout) to the floor in
  `mutants-rust.toml`. The floor ratchets like `coverage-rust.toml`: the measured score rounded
  down, raised when it rises, never lowered to turn a run green. A pull request judges only the
  mutants in its own diff (`--in-diff`); the full tree runs weekly and on demand, which is the
  number the floor follows. A full run takes about ten minutes, too slow for every push.
- **Property tests.** Every `root_ops_test.rs` states its aggregate's invariants with `proptest`
  (pinned, default features off) beside the example tests: what an op preserves (identity,
  ownership, creation time), what it guarantees whatever the input state, and where a guard draws
  its boundary. They run in the unit suite; no new test kind, no new file.
- **Handler shape** (`crates/architecture.toml`, each with a probe):
  `handler-size-ceiling` (120 lines), `handler-attributes` (only `tracing::instrument`, `doc`,
  `cfg`, `allow`, `expect`), and `handler-imports` / `query-handler-imports` (a command handler
  names its own domain, the kernel, cqrs, unit_of_work, its crate and plain value crates; a query
  handler swaps unit_of_work for database). One public handler per file was already a rule.
  Every handler on main passed them as measured, so none carries an exemption.
- **Scaffolding.** `cargo xtask new <command|query> <module> <snake_name>` writes the message,
  handler, handler test (an integration test for a query) and `mod.rs`, adds the message to the
  module's group and binds the handler first in its dispatcher. The message starts empty and
  infallible (`Success = ()`, `Failure = NoFailure`), so the result compiles, passes every
  architecture rule and its own test before any logic exists; an xtask test proves it by
  scaffolding into a copy of the tree.

## Consequences

- A factory change that weakens a test enough to let a mutant through fails its pull request,
  and the weekly run catches drift in code no pull request touched.
- Endpoints, event handlers and whole modules are not scaffolded yet: an endpoint needs a
  contract and a choice of group, a module touches a dozen registration sites. Both are the next
  increment, written against what the command and query scaffolders prove works.
- The handler ceilings are a reviewed edit in `crates/architecture.toml`, never a fix.
