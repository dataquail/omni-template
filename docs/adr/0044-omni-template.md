# ADR-0044: omni-template, a repository of its own

- Status: Accepted
- Date: 2026-12-16
- Amends: ADR-0039 (Worker names become `omni-<stage>-<role>`).

## Context and Problem Statement

The Rust rewrite (ADR-0041) was written as PR #231 of `dataquail/functional-domain-driven-hexagon`,
a TypeScript reference application. What it produced is no longer a port of that application: it
is the starting point for a template meant to carry most new projects — a Rust modular monolith a
software factory extends, running on a small VM as one native binary or on Cloudflare Workers.
Keeping it as a branch of the reference repository would tie the template's history, CI and
deployed resources to a codebase with a different purpose.

## Decision

- The tree of PR #231 (`b6a589e`) is imported into `dataquail/omni-template` with fresh history;
  the PR is closed and its branch deleted.
- The Alchemy stack is renamed from `hexagon` to `omni`, so every Worker, queue, database and
  state path it derives is named for this repository and a deploy here cannot address the old
  repository's resources. Workers are named `omni-<stage>-<role>`.
- The deploy, preview and kill-switch workflows stay disabled until this repository has its own
  Cloudflare and Neon credentials.
- The work ahead is `docs/plan/ROADMAP.md`. ADRs keep their numbers and remain the record of why
  the code is shaped as it is; the roadmap records what comes next.
- Dependency updates are batched: Dependabot runs weekly with every ecosystem grouped (npm,
  cargo, GitHub Actions), and the auto-merge workflow is removed — it failed at startup in the
  old repository as well, and merges go through the same green-CI gate as every other change.

## Consequences

- History before the import lives in `dataquail/functional-domain-driven-hexagon`; `git blame`
  here starts at the import commit.
- Cargo dependencies are now watched by Dependabot; they were not before.
- A first deploy needs repository secrets and variables (`CLOUDFLARE_*`, `NEON_*`, `APP_DOMAIN`)
  and re-enabling the three workflows.
