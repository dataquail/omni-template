# ADR-0049: goodbones as a released binary, and no architecture plugin in oxlint

- Status: Accepted
- Date: 2026-12-22
- Amends: ADR-0025, ADR-0028, ADR-0029, ADR-0030, ADR-0033
- Amended: 2026-12-26 — goodbones 0.4.0 judges JavaScript and declaration files, reads a `<script>`
  tag with a `>` in an attribute, and fails on a file it cannot parse. See "Consequences" below.
- Amended: 2026-12-28 — goodbones 0.5.0 reads the Rust workspace too, under a manifest of its own. See
  "The Rust policy" below.
- Amended: 2026-12-30 by [ADR-0050](0050-one-architecture-engine-for-the-rust-workspace.md) — the
  xtask's engine is gone, and goodbones alone holds the Rust policy.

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

### The Rust policy (2026-12-28)

goodbones 0.5.0 can state every rule of `cargo xtask arch` (ADR-0042). They are in
`crates/architecture.yaml`, with their expectations in `crates/architecture.test.yaml`.

- **Two manifests, not one.** `ARCHITECTURE_CONFIG` names the Rust one. Included from the root it would
  share the root's `limits`, which count the whole policy: the ceiling of 0 on unrestricted tiers would
  become 25, and the `imports` floor would fall from 94% to 28%, for TypeScript as well. The Rust policy
  could also not be checked without `node_modules`. The cost is a second set of scripts (`*:rust`), and
  that no command, page or editor session shows both.
- **CI's Rust job installs the binary by itself**, calling `scripts/install-goodbones.sh` with the
  version that `prepare` names, since it installs no packages.
- **The hook runs the Rust check and not its expectations**, which take far longer; `check:rust` runs
  both.
- **The xtask's engine stays beside it** until both are shown to give the same verdicts. Until then a
  rule is changed in both files.

## Consequences

- `pnpm lint` no longer reports an architecture violation, and neither does the oxlint extension in
  an editor. `goodbones-lsp` does, for whoever sets it up.
- **Some files the plugin judged are now judged by nothing**, and the check does not say so. The npm
  CLI had the same gaps; the plugin covered them. They are goodbones' to fix, and this repository
  builds no workaround:
  - Folders named `build`, `dist`, `coverage`, `.next` or `storybook-static`, at any depth
    ([goodbones#330](https://github.com/dataquail/goodbones/issues/330)). Of these `pnpm lint` reached
    only `.next`; Git ignores the rest. None today.
  - TypeScript outside `packages/`, for the repo-wide denies and the unresolved-import error. The
    plugin saw such a file only when it was committed; CI never did. The tracked ones are all files
    oxlint ignores, so this concerns new ones.
- Amended 2026-12-26: the list above also named two gaps of 0.2.0 that 0.4.0 closes: `.js`, `.jsx`,
  `.mjs`, `.cjs` and `.d.ts` files ([goodbones#317](https://github.com/dataquail/goodbones/issues/317)),
  and a `.svelte` file whose `<script>` tag has a `>` inside an attribute
  ([goodbones#180](https://github.com/dataquail/goodbones/issues/180)). A JavaScript or declaration
  file that any committed `.gitignore` names, at any depth, is still not walked, even a tracked one
  ([goodbones#335](https://github.com/dataquail/goodbones/issues/335)); oxlint skipped those too, and
  none is tracked today.
- A package that only another workspace package declares is now reported as unresolved, not by the
  rule that forbids it. The npm bins exported a `NODE_PATH` that found it from anywhere
  ([goodbones#294](https://github.com/dataquail/goodbones/issues/294)). The check fails either way.
- The hook reads the working tree, not the index. For a partly staged file, CI is the authority.
- Dependabot does not see the version. An upgrade is an edit to `prepare`, checked by `lint:rules`
  and `lint:edges`.
- A repo-wide prohibition is named by its position (`repo/deny-3`), so inserting one renumbers the
  expectations and probes after it.
- The Rust workspace is untouched: `cargo xtask arch` and `crates/architecture.toml` (ADR-0042) state
  rules goodbones has no vocabulary for yet. Amended 2026-12-28: goodbones 0.5.0 has it.
