# ADR-0049: goodbones as a released binary, and no architecture plugin in oxlint

- Status: Accepted
- Date: 2026-12-22
- Amends: ADR-0025, ADR-0028, ADR-0029, ADR-0030, ADR-0033

## Context and Problem Statement

ADR-0029 took the architecture engine as npm packages, with two hosts: an oxlint plugin for the
editor and `pnpm lint`, and the `architecture` CLI for the whole tree. goodbones 0.2.0 replaces both
with one Rust binary, `goodbones`, and a language server, `goodbones-lsp`. It ships from GitHub
releases, and nothing new is published to npm.

The pre-commit hook ran only `lint-staged`, so it enforced the policy through the oxlint plugin and
nothing else. Removing the plugin alone would have removed the policy from the hook.

## Decision

- **`goodbones check packages` is the one gate**, as `pnpm lint:architecture`: in `check:all`, in
  CI's lint job, and in `.husky/pre-commit` on a line of its own. As a `lint-staged` task it would
  not run on a commit that only deletes files, and a deletion can break a file nobody staged. The
  oxlint plugin and its six `architecture/*` rules are gone.
- **The binary is installed by `prepare`**, from an unchanged copy of goodbones' own install script
  (`scripts/install-goodbones.sh`), at the exact version that line of `package.json` names. The
  script verifies the archive's SHA-256 and uses no network when that version is already there.
- **`SKIP_GOODBONES` skips the download**, and CI's `setup` action sets it unless a job passes
  `goodbones: "true"`. Every job that installs the packages runs `prepare`, the deploys and the kill
  switch included, and only the lint job uses goodbones. A release host that does not answer must
  not be able to stop a deploy or a kill switch. A job that skips it by mistake fails on a missing
  command, never quietly. No CI cache holds `node_modules`, so no job inherits another's choice.
- **The edge table is `architecture.test.yaml`**, run by `goodbones test` as `pnpm lint:edges`.
  Every row of `scripts/architecture-edges.mjs` moved with its verdict, and each refusal now names
  the rule that refuses it.
- **`lint:rules` keeps its sixteen architecture probes**, judged by `goodbones check --json` on the
  file and the rule. `goodbones test` cannot state a `members`, `surface` or structure rule, and it
  resolves nothing on disk. A check that could not run fails the script.
- **The script names stay** (`lint:architecture`, `lint:edges`, `architecture:*`): they name what
  this repository asks, not the tool that answers.

## Consequences

- `pnpm lint` no longer reports an architecture violation, and neither does the oxlint extension in
  an editor. `goodbones-lsp` does, for whoever sets it up.
- The hook reads the working tree, not the index. For a partly staged file, CI is the authority.
- Dependabot does not see the version. An upgrade is an edit to `prepare`, checked by `lint:rules`
  and `lint:edges`.
- A repo-wide prohibition is named by its position (`repo/deny-3`), so inserting one renumbers the
  expectations and probes after it.
- The Rust workspace is untouched: `cargo xtask arch` and `crates/architecture.toml` (ADR-0042) state
  rules goodbones has no vocabulary for yet.
