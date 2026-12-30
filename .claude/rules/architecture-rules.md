# Rule: architecture rules (the manifest)

**Scope:** the whole repo — read before adding, changing, or removing an architectural check.
**Backing ADRs:** 0008 (architecture enforcement), 0025 (oxlint as the linter), 0027 (architecture rules as configuration), 0028 (the manifest), 0029 (the engine as a dependency), 0030 (surfaces, graph rules and ratchets), 0031 (the manifest as YAML, one file per package), 0033 (campaigns), 0042 (the Rust workspace's enforcement), 0049 (the goodbones binary).

Two policies, one per language, neither reaching the other. goodbones reads **one manifest at a
time**: the root's `architecture.yaml`, or the one that `ARCHITECTURE_CONFIG` names. That holds for
every verb, `explain` and `browse` included, and for the language server. The `*:rust` scripts set
the variable to `crates/architecture.yaml` and the others to `architecture.yaml`, whatever the shell
has; a plain `goodbones` command answers for TypeScript only while the variable is unset.

| Tree                       | Policy                                                                               | Engine                                                        | Gates                                                                                                                                                                   |
| -------------------------- | ------------------------------------------------------------------------------------ | ------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `packages/*` (TS)          | `architecture.yaml` + `packages/<package>/architecture.yaml`                         | the `goodbones` binary                                        | `pnpm lint:architecture`, `lint:edges`, `lint:rules`                                                                                                                    |
| `crates/`, `xtask/` (Rust) | `crates/architecture.yaml`, `crates/architecture.toml`, `deny.toml`, the crate graph | the `goodbones` binary, `cargo xtask arch`, cargo-deny, rustc | `pnpm lint:architecture:rust`, `lint:edges:rust`, `lint:rust-architecture`, `lint:rust-probes` (all in `pnpm check:rust`) — see [the Rust section](#the-rust-workspace) |

# The TypeScript packages (goodbones)

`goodbones check packages` is the gate: one binary evaluates one assembled manifest
over the whole tree. `pnpm lint:architecture` runs it, in the pre-commit hook, in
`check:all` and in CI's lint job.

| Where                                       | What it owns                                                                                                                      |
| ------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `architecture.yaml`                         | the repo-wide policy: resolve, aliases, `deny`/`exports`, `graph`, `limits`, `campaigns`, the shared `defs`, and the tree's index |
| `packages/<package>/architecture.yaml`      | that package's node of the tree, beside its own code, with the `defs` only it uses                                                |
| the `goodbones` binary, pinned in `prepare` | the engine: lowering, matching, the graph, the anti-vacuity guard, the TypeScript parser (with `.svelte`) and resolver            |
| `scripts/lint-rule-probes.mjs`              | `pnpm lint:rules` — each lint rule, and each family of the policy, still fires on a planted violation                             |
| `architecture.test.yaml`                    | `pnpm lint:edges` (`goodbones test`) — the policy still refuses and allows the edges and shapes it should                         |
| `.architecture-campaigns/`                  | the campaigns' ledgers, when one is declared                                                                                      |
| `scripts/lint-rules/`                       | the seven hand-rolled `local/*` AST rules that are not boundary rules                                                             |

**The engine is an installed binary, not source here.** `prepare` runs
`scripts/install-goodbones.sh`, an unchanged copy of the install script goodbones
releases, which downloads the exact version named in that line of `package.json`,
checks its SHA-256 and puts `goodbones` and `goodbones-lsp` in `node_modules/.bin`.
To upgrade, change that version, then run `pnpm lint:rules` and `pnpm lint:edges`,
which is where a behaviour change in the engine shows up; Dependabot does not see it.
`SKIP_GOODBONES=1` skips the download: CI's `setup` action sets it for every job that
does not pass `goodbones: "true"`, so a job that runs a goodbones command must pass it
(ADR-0049). Never run it through `npx`: it is not an npm package.

Its reference documentation is at <https://dataquail.github.io/goodbones>, and
`goodbones <verb> --help` is the authority on a verb. This repo owns the **policy** —
the manifest, the probes, the expectations — and nothing below describes the engine.
Changing how a rule family behaves means a release there, not an edit here (ADR-0029).

**One policy, several files, one evaluation.** The manifest is a data file —
`architecture.yaml` at the repo root; the engine discovers exactly one of
`architecture.yaml`, `.yml`, `.json` or `.config.mjs` there and refuses a
repository that has two. Under `tree`, each package's key is
`{ include: packages/<package>/architecture.yaml }`: the file beside the package
holds that one node, and is **replaced whole** — nothing may be written beside
`include`, and there is no merge. The root is therefore the index of the policy:
read its `tree` and you have seen every file that takes part. A package's own
file may carry a `$schema` (the node schema, `architecture-node.schema.json`) and
a top-level `defs`; every file's `defs` share one namespace, and a name defined
twice is refused naming both files. Put a fragment in the narrowest file that
covers all its users — `web-unit-test-file` and `view-file` in web's,
`frontend-test-file` (web _and_ components) in the root. Do **not** split
the _run_ to match: a rule fires on the **importing** file,
so a per-package check would silently disarm every rule whose importer lives on
the other side — the repo-wide prohibitions, which must reach every file, and
every `importedBy`. Rules, probes, coverage and the baseline are computed on the
assembled manifest; an error inside an included file is reported as
`packages/web/architecture.yaml:12:5`. One config, one baseline, one
`explain`, one CI step.

The first line of each file names the JSON Schema the engine generates from its
own decoder, so an editor with the YAML language server completes every key and
flags a misspelled one before the loader runs; what the schema does not catch,
the loader reports with the file, line and column. **Quote every glob and every
message**: a bare `*` opens an alias, `@` and a backtick are reserved, `{` opens a
flow mapping, and ` #` starts a comment. Long messages are `>-` folded block
scalars. Prettier formats the files on commit like any other YAML.

## The manifest

It reads like a directory listing. A key ending in `/` is a folder, anything else
is a file, and everything the architecture says about a part of the tree is
written **at that part of the tree**:

```yaml
"features/{feature}/":
  message: "…what this folder admits…"
  children:
    "*.view.svelte":
      use: web-view-file # members: no rune but $props; imports: its ViewModel, the bridge, …
      requires: ["{base}.view-model.ts"]
    "*.view-model.ts":
      requires: ["{base}.view-model.test.ts"]
      members: [{ use: runs-no-effect }]
      imports: { message: "…", external: [effect], allow: ["~/web/services/**", …] }
    "*.view-model.test.ts": { use: web-unit-test-file }
```

| Field        | Question it answers                             |
| ------------ | ----------------------------------------------- |
| `imports`    | what may this reach?                            |
| `importedBy` | who may reach this?                             |
| `members`    | which names may it declare or call?             |
| `surface`    | what may it export?                             |
| `requires`   | which siblings does this file owe?              |
| `children`   | which files and folders does this folder admit? |

Repo-wide statements sit at the top level: `deny` (prohibitions that hold
everywhere), `exports` (who may import a given exported symbol, and in which
binding form), `graph` (cycles, orphans and transitive reach — see below) and
`limits` (the policy's own ratchets) and `campaigns` (migrations in progress, each with a
ledger — see below).

## Reuse: `defs` and `use`

The top-level `defs` map names fragments — a whole node, an `imports` object, an
`importedBy`, or one rule of `members`/`surface`/`exports`/`deny` — and
`{ use: <name> }` anywhere below is replaced by a copy of the fragment before the
manifest is decoded. A key written beside `use` overrides the fragment's key of
the same name **shallowly**: a list replaces the list, it does not merge with it.
That is why every root that adds a default-export exemption repeats
`**/vitest.config.ts` beside its own — and why a fragment that would need a
partial override is two fragments. There is no interpolation and no deep merge
(`include` splits files, `use` shares fragments, and neither merges); a fragment
may itself `use` another, a cycle is refused, and so is a name `defs` does not
contain. The schema admits `use` at node, `imports` and
rule-item positions, not inside an `allow` list — so a shared consumer list is a
whole `importedBy` fragment (`port-consumers`, `acl-port-consumers`), not a list
fragment. Reach for `defs` before a YAML anchor: an error inside a merged key
cannot name its line, and a fragment's can.

## Naming

`children` says which stereotypes a folder admits; `name` says what the concept
name in front of the stereotype may look like — the degree of freedom a taxonomy
alone leaves open, and the one an agent drifts through first. It takes
`"kebab-case"`, `"camelCase"`, `"PascalCase"`, `"snake_case"`, `{ regex, message }`
or `{ like: "{capture}" }`, and it **inherits like `imports`**, so a tier states it
once.

A file's concept name is its basename up to the **first dot** — `todos` in
`todos.repository-live.ts` — not what a `*` matched, which would swallow a
compound stereotype. A folder node's `name` also judges its own segment when its
key declares a capture, which is what refuses a module folder named `Todos_V2`.

`{ like: "{subdomain}" }` on `domain/{subdomain}/*.root.ts` is the cross-reference
the other forms cannot express: a subdomain folder is the aggregate, so `todo/`
holds `todo.root.ts` — a rule the TS server needed and the Rust `root-named-for-subdomain` now
states. This repo declares kebab-case for web, components, identity and infra; PascalCase for `contracts/src`
(Effect-style module names); and two regexes carrying a named exception each —
`Database.ts` and `features/__root/`.

## Surface: what a file may export

`surface` is an array on a node; on a folder it covers the subtree, like
`members`. Each entry **selects** export sites — `kinds` (`named`, `default`,
`namespace` for `export *` and `export * as`), `declares` (what the site was
declared as: `function`, `class`, `variable`, `type`, …), `reexport`, `match` —
and makes **exactly one demand** of them: `forbid` (the default when none is
written), `allow`, `convention`, or `count`. `except` lists files under the node
the entry does not apply to, so a framework's exemption is written beside the
rule that grants it rather than in a linter override somewhere else.

What this repo states with it:

- **No default exports**, at every root, except where a framework demands one —
  SvelteKit and Vite config, migrations, stories and the Storybook config, vitest
  configs and `globalSetup`. The `no-default-exports` fragment under `defs` is
  the one entry, `use`d per root with that root's own `except` list. It replaced
  `local/prefer-named-exports` and its five overrides.
- **No `export *`** in web's test fixtures, except the fixtures barrel; the
  contracts and components barrels are deliberate and outside the rule.
- **A test exports nothing** — the other half of "nothing imports a test".
- **The stack and a vitest config export only their default** (`@org/infra`).

The server's surface rules (one `*Handler` per handler file, ports declare no
value, the peer-surface naming) are Rust rules now: `[[surface]]` in
`crates/architecture.toml`.

## Patterns

Globs over repo-relative paths, matched against **fully resolved** targets:

|          |                                                        |
| -------- | ------------------------------------------------------ |
| `*`      | part of one path segment                               |
| `**`     | any number of segments; `a/**` matches `a` itself      |
| `{name}` | captures one segment in a key; refers back to it below |
| `[A-Z]`  | a character class, passed through as written           |
| `a \| b` | several patterns sharing one node                      |

A `{capture}` may **not** appear in `importedBy.allow`: that list is matched
against the importing file, while the capture was declared by this file's path.
The compiler refuses it rather than emit an exemption that silently never
matches. A graph rule's globs carry no captures either — "a different module"
is not something they can say.

## Tight by default; laxity is opted into by name

A folder admits only the children it lists; a file may import only what it or an
ancestor allows. Three escape hatches, all greppable:

- **`reset: true`** — stop inheriting ancestors' allowances.
- **`unrestricted: true`** — this tier has no allowlist yet. Required whenever a
  node states `imports` without an `allow`, so an untightened tier is a sentence
  someone wrote rather than a gap nobody noticed.
- **`layout: open`** — this folder does not enumerate its file names. It still
  claims the folder, so the taxonomy root does not fire.

**Prohibitions are the exception.** A `deny` is emitted once over the subtree
that declares it and always accumulates, so no node can make a subtree quieter
than its ancestors. An exemption to a prohibition is declared _by the
prohibition_ (`except`, `matchNot`) — never by the tier escaping it.

## Export restrictions see every binding form

An `exports` restriction speaks to the binding forms its `kinds` lists, default
`["named"]`. Every whole-module form — `import * as`, `export *`,
`export * as`, `import()`, `require()`, `import x = require()` — is the one
`namespace` binding, named `*`, so a rule listing `symbols` cannot also list
`namespace` (there is no name to match) and is refused at load — so fencing a
named export takes two restrictions, one naming the symbols and one refusing the
namespace form that would carry them past it unnamed. The TS server's bus
factories were fenced that way; the one restriction left,
`no-effect-namespace-imports`, refuses a named import off an Effect barrel.

## Graph: the whole repository at once

A per-file rule cannot answer "does anything import this?" or "can this reach
that through three other files?". The top-level `graph` section can:

```yaml
graph:
  cycles: [{ name, message, within, withinNot? }]
  orphans: [{ name, message, within, withinNot?, entry }]
  reach: [{ name, message, from, fromNot?, to, toNot?, via? }]
```

- `no-cycles` covers every package. It overlaps oxlint's `import/no-cycle`, which
  stays on: the oxlint rule is per-file at editor speed, this one has a scope,
  reports each strongly connected component once with a set-stable subject, and
  lands in the baseline.
- `no-orphans` says a file nothing imports is dead, unless it is an **entry**:
  something outside the graph loads it — a test runner by glob, a process by
  `bin`, a framework by convention. Every `entry` is a claim of that shape, listed
  with its reason. Fakes are `withinNot`: the taxonomy owes a fake to its port
  whether or not a test currently takes it. **Do not list a path as an entry to
  make a finding go away** — the first run of this rule found and deleted three
  dead files.
- `reach` states what a tier may reach transitively; `via` names a mediating tier
  a route may step onto. The one rule left, `contracts-reach-nothing`, says
  `@org/contracts` reaches no other package. It fires on a synthetic route in
  `lint:edges` as well. (The server's reach rules — domain and use cases reach no
  adapter — are the Rust crate graph now.)

## Limits: the policy's own ratchets

```yaml
limits:
  unrestricted: 0
  partial: 0
  coverage: { imports: 0.94, structure: 0.81, members: 0.41, surface: 0.94, graph: 1 }
  conformance: { residue: 0, vacant: 0, slack: 2, concentration: 0 }
```

The cutover (ADR-0041) re-measured every number over the 375 files left once the
TS server, jobs and database packages were deleted (they had been 1042):
`unrestricted` 1→0, `imports` 0.96→0.94, `structure` 0.87→0.79, `members`
0.15→0.40, `vacant` 7→0, `slack` 23→4. The server was the most tightly governed
tree, so imports and structure fell with its share of the denominator — not
because a rule was weakened.

The `unrestricted`/`partial` ceilings cap the tiers that say "not tightened yet"; they
are checked at load. The `conformance` ceilings are covered below. The floors are the fraction of walked files each family reaches, checked
by `lint:architecture`; set each to what `pnpm architecture:coverage` reports,
rounded **down** to two decimals. Raise a floor when coverage rises; never lower
one to make a red run green — the fix is a rule that reaches the files, or a file
moved under one. `structure` counts **enumerated** folders only; an open folder is
claimed, not policed, and does not count.

## Conformance: what `check` measures but does not gate

`pnpm architecture:conformance` is a measurement, not a gate — it never fails, and
`--against <manifest>` measures the tree against a policy it is not yet held to.
`--json` emits a versioned snapshot (`manifest.sha256` says whether the policy moved;
violations are keyed by fingerprint). Beyond what `check` reports it names five things:

- **residue** — files no family reaches. The coverage floors bound the fraction; this
  lists the files.
- **vacant** — nodes that state an import allowlist and select no walked file: a tier
  declared ahead of its first file, or a pattern that no longer matches anything (a `*.test.ts` node one folder above where the tests live).
  Their allowances are not counted as slack. Delete the stale ones; keep the tiers.
- **slack** — `imports.allow` / `imports.external` entries no import in the tree uses,
  vacant nodes excluded. An entry that arrived through `use` is reported once against
  the fragment, and only when no node granted it uses it. Every line here is a line to
  delete or a decision to write beside the node.
- **concentration** — a fragment entry used at fewer than half the nodes granted it. Not
  slack, but a per-file permission written as a many-node allowance (one test's SDK
  granted to every test tier): the shape of an allowlist widened to make one build green.
  The fix is a narrower node or a fragment per kind, never a wider fragment — which is
  why web has a fragment per test kind and the singleton needs sit at their own node.
- **cycles** — every cycle in the walked graph, inside a `cycles` rule's scope or not.

The first four are held to ceilings in the manifest, `limits.conformance`
(`{ residue, vacant, slack, concentration }`), and `pnpm lint:architecture` fails
"conformance above ceiling" when a count exceeds its line. They ratchet like the coverage
floors: lower a ceiling when the number falls, never raise one to make a red run green.
`pnpm architecture:conformance` prints each measure with its ceiling beside it and says
when a count has fallen enough to lower one. There is no `cycles` ceiling: the `no-cycles`
graph rule already fails `check` on any cycle. `residue` sits at zero; the other three are
ceilings on acknowledged debt, each line of which the conformance report names.

## Campaigns: a migration as an object

A rule says what may never happen. A **campaign** names what the code is moving _away
from_, ledgers every place it still occurs, and refuses to let the count rise unrecorded.
This repo declares none today, so the manifest has no `campaigns` key; to open one, start
from the [reference](https://dataquail.github.io/goodbones/campaigns/getting-started/introduction/).
`pnpm lint:architecture` judges its findings against its ledger, never against the baseline;
`pnpm architecture:campaigns` prints where it stands, `goodbones objectives clear packages`
reconciles the ledger with the code, and `goodbones objectives concede` records why a count
may rise.

It has run two on the npm engine (ADR-0033), and both closed with their pattern made
impossible rather than merely at zero: `lint-warnings`, when `pnpm lint` took
`--deny-warnings`, and `effect-diagnostics`, when `pnpm check:effect` came to fail on a
finding at any severity. Close the next one the same way, and delete the campaign and its
ledger in the change that fixes the last finding.

## Every rule proves itself

The manifest compiles to flat rules, each with a probe. Most are generated from
the node's own path: a rule whose globs match nothing, or whose demand nothing
could violate, fails to compile. **No verb runs if any rule fails its own probe.**

A generated probe never meets a parser, so a rule about a **declaration shape**
can pass it and read nothing. `members`, `exports` and `surface` therefore accept
an **authored** probe — a snippet parsed at load, out of which the rule must
report a site. `members` takes `probe: { source, name | symbol }`; `surface`
takes `probe: { source }` alone. Web's View and ViewModel rules carry one each,
written as the Svelte script block or the call a ViewModel must not make,
because a `surface` or `members` rule is a family `lint:edges` cannot reach.
When a rule is about what a declaration looks like, write the probe in
that shape, then weaken the probe once and confirm the loader refuses: it reports
`these rules do not report their own probe, so they enforce nothing`.

Two gates back that up, and they answer different questions:

- `pnpm lint:rules` — the **wiring**: it plants each violation as a real file, so the
  walk, the parser (a `.svelte` component's script blocks included) and the resolver all
  take part. 33 probes: 18 judged by one `goodbones check packages --json`, matched on
  file and rule name, ten by oxlint and five by ESLint (`linter: "eslint"`, the Svelte markup
  rules oxlint cannot see, ADR-0036, ADR-0037). A policy that does not load fails the run;
  it never reads as "no findings".
- `pnpm lint:edges` — the **semantics**: `goodbones test` holds the policy to
  `architecture.test.yaml`, 50 imports and 6 graph shapes with expected verdicts. No file
  named there has to exist. Write each refusal with the rule that refuses it (`by`, the
  name `check --json` prints) and the nearest legal import beside it: a policy that refuses
  everything is as broken as one that refuses nothing. An `allowed` no rule has a say in
  fails as `vacuous`. A row that changes verdict is either a regression or a decision.
  An `imports` or `graph` row states an import, export or graph rule; `members`, `surface` and
  structure are probed in `lint:rules`, over real files. (A `plants` row can state every family,
  over source held in memory; the Rust expectations are written that way.) A repo-wide `deny` is named by position
  (`repo/deny-3`), so inserting one renumbers the rows after it.
  The Rust counterparts are `pnpm lint:edges:rust` and `cargo xtask arch-probes`.

## Resolution

`resolve.scopes` maps a file pattern to a language pack and that pack's options —
`{ files, language: typescript, options: { tsconfig } }`, where the tsconfig is
the one whose `paths` resolve the scope. The catch-all scope (`files: ""`) comes last. Those tsconfigs carry
**extensionless** path targets: a mapped target is a template, so `@/x/y.js`
against a `.js`-suffixed mapping looks for `y.js.js`; the resolver maps `.js` to
`.ts` on the specifier itself.

**An unresolved import is a hard lint error**, not a skip — an import nobody can
resolve is an import no rule can police, so failing open would disarm every rule
about that package at once without changing a line of config.

A runtime-provided module with no file on disk — `cloudflare:workers` — is not a
Node builtin, so the resolver cannot see it. `tsconfig.resolve.json` maps it to
its declaration in `@cloudflare/workers-types`, which is the path the
`cloudflare:workers` deny matches; do not list it in `ignoreUnresolved`, which
would skip the edge and the deny with it.

## The CLI, and the baseline

```
pnpm lint:architecture              # goodbones check: every family, the graph rules, the coverage floors, the conformance ceilings, the baseline ratchet
pnpm lint:edges                     # goodbones test: what the policy is expected to allow and refuse
pnpm architecture:baseline          # record the violations this repo carries
pnpm architecture:explain <file>    # which rules of every family select this file, and why
pnpm architecture:facts <file>      # what the parser read: edges, bindings, members, calls, exports
pnpm architecture:coverage          # reach per family, and the adoption backlog
pnpm architecture:conformance       # residue, vacancy, slack, concentration, each beside its ceiling — a measurement, never a failure
pnpm architecture:campaigns         # where each campaign stands
pnpm architecture:browser           # the policy and the tree as a page, at http://127.0.0.1:4321
```

These answer for `packages/`. For `crates/` and `xtask/`, `lint:architecture`, `lint:edges` and
`architecture:{explain,facts,coverage,conformance,browser}` each have a `:rust` twin
(`pnpm architecture:explain:rust <file>`). There is no command over both.

`explain` answers "what governs this file?", which a tree answers well and a flat
config badly. `facts` answers the other half — what those rules are evaluated
against — so a rule that "should fire" and does not is one of two mistakes you
can tell apart: the pattern does not select the site, or the site is not a fact
the extractor reads. Write a new `members` or `surface` rule against `facts`
output, not against what you remember a file exporting.

**The baseline is a ratchet, not a suppression list.** `.architecture-baseline.json`
records violations a repository is carrying while it adopts a rule — the
alternative to carrying them is not turning the rule on. Two properties make it
a ratchet:

- Entries are **line-independent fingerprints** (`kind|rule|file|subject`), so an
  entry survives edits to the file it names. One keyed on a position would go
  stale on the first reformat and silently re-admit what it recorded.
- **A stale entry is an error.** Fix a violation and `lint:architecture` fails
  until its line is gone. Otherwise the floor never rises and the file stops
  describing anything real.

This repo carries none, and the file does not exist. Keep it that way: a finding
from a new rule is a fix or a decision written beside the rule, not a baseline
entry.

## The hook, and the editor

`.husky/pre-commit` runs `pnpm lint:architecture` and `pnpm lint:architecture:rust` on lines of
their own, after `lint-staged`, whatever is staged: a manifest edit or a deletion can break a file nobody touched. It
reads the working tree, not the index, so for a partly staged file CI is the authority.

`goodbones-lsp`, installed beside `goodbones`, shows the same findings in an editor.
Point a generic LSP client at `node_modules/.bin/goodbones-lsp`; its default root is
already `packages`. A server reads one manifest, so that one shows nothing for `crates/`. For the
Rust policy, start a server with `ARCHITECTURE_CONFIG=crates/architecture.yaml` in its environment
and `{ "roots": ["crates", "xtask"] }` as its `initializationOptions`. See the
[editor setup](https://dataquail.github.io/goodbones/language-server/editors/).

## What it cannot see

A green `pnpm lint:architecture` says nothing about what is listed here, and the check
does not mention any of it. The oxlint plugin judged the folders and the TypeScript outside
`packages/` until ADR-0049; the fixes belong to goodbones, so do not work around them here.

JavaScript (`.js`, `.jsx`, `.mjs`, `.cjs`) and declaration files are walked and judged like
TypeScript, and a file goodbones cannot parse fails the check, with the
exceptions below.

- **Some CommonJS**, in a `.ts` file too
  ([goodbones#331](https://github.com/dataquail/goodbones/issues/331)). `module.exports` is not read
  as an export, and `module.require("x")` and `require.resolve("x")` make no import edge. A plain
  `require("x")` is judged.
- **A Svelte `<script>` that does not parse, unless it stands at the head of the component**
  ([goodbones ADR 6](https://github.com/dataquail/goodbones/blob/main/docs/adr/0006-a-file-that-does-not-parse.md)).
  Behind markup or a `<style>` it is not reported, and neither is one whose opening tag is mistyped.
  Keep a component's scripts at its head.
- **A folder named `build`, `dist`, `coverage`, `.next` or `storybook-static`**, at any depth
  ([goodbones#330](https://github.com/dataquail/goodbones/issues/330)). Never give a source folder one
  of these names. Git ignores all but `.next` here.
- **TypeScript outside `packages/`** (`scripts/`, `tools/`, the root). `check` is given
  `packages`, as CI always was, so the repo-wide denies and the unresolved-import error stop
  there. The plugin applied them to such a file when it was committed.
- **A JavaScript or declaration file that any committed `.gitignore` names**, at any depth and even
  if it is tracked ([goodbones#335](https://github.com/dataquail/goodbones/issues/335)): one under
  `tmp/` or `test-results/`, say, or any `.js` or `.d.ts` under `packages/*/src/` except
  `packages/web/src/app.d.ts`, which `.gitignore` negates. Negate a hand-written one there too;
  never `git add -f` it. An extensionless import of an ignored `.d.ts` still resolves, so nothing
  reports that the file is unjudged.
- **A Svelte component's markup.** An element, an attribute or an expression in the template
  is ESLint's (`pnpm lint:svelte`, ADR-0036). goodbones reads the script blocks.

oxlint's own `import/no-cycle` stays enabled beside the `no-cycles` graph rule, for
editor-speed feedback, and is probed like everything else.

# The Rust workspace

**Backing ADRs:** 0042, 0049. Nothing in the root's `architecture.yaml` reaches `crates/`.

**Two engines hold the same rules for now.** `crates/architecture.yaml` (goodbones) states every rule
of `crates/architecture.toml` (`cargo xtask arch`), and is meant to replace it. Until it has, a
change to a rule goes in both files, with its expectation in `crates/architecture.test.yaml` and its
probe in the xtask.

| Where                                                       | What it owns                                                                                                                                                                                                                                                                                                                                                           |
| ----------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| the crate graph (rustc, Cargo)                              | a crate names only what it depends on; Cargo refuses cycles — the TS `imports` between tiers and modules, `no-cycles` and every `reach` rule, by construction                                                                                                                                                                                                          |
| `crates/architecture.yaml`, `crates/architecture.test.yaml` | the goodbones manifest over `crates/` and `xtask/`, crate allowlists included, and what it is expected to refuse and allow                                                                                                                                                                                                                                             |
| `crates/architecture.toml`                                  | the manifest `cargo xtask arch` reads: `[[crate]]` kinds (per-kind workspace / external / dev allowlists, `{module}` captured, `only` and `optional` grants), `[[crate_check]]`, `[[crate_feature]]`, `[[folder]]`, `[[requires]]`, `[[naming]]`, `[[surface]]`, `[[members]]`, `[[uses]]`, `[[mod_tree]]`, `[[sql]]` + `[schema_by_module]`, `[[grouped]]`, `[slack]` |
| `deny.toml`                                                 | cargo-deny: licences, advisories, sources (omni-kit's git repository allowed), and the crate bans with `wrappers` (`tokio-postgres`/`deadpool` only in `omni-postgres`, `worker` only in `platform-worker` and omni-kit's host crates, axum/reqwest/`<m>-exports` per enumerated module; no openssl / native-tls)                                                      |
| `clippy.toml`, `[workspace.lints]`                          | the panic family denied (`unwrap`, `expect`, `panic!`, indexing, string slicing, printing), admitted in tests; `unsafe_code = "forbid"`                                                                                                                                                                                                                                |
| `xtask/src/probes.rs`, `xtask/fixtures/workspace`           | the proof table: every rule's probe, the allowed cases, real-tree edges                                                                                                                                                                                                                                                                                                |

- **`pnpm lint:architecture:rust`** is `goodbones check crates xtask` under `ARCHITECTURE_CONFIG`. It
  needs the binary and no `node_modules`; CI's Rust job calls `scripts/install-goodbones.sh` for the
  version that `prepare` names. It runs in the pre-commit hook too.
- **`pnpm lint:edges:rust`** is `goodbones test` over `crates/architecture.test.yaml`: 244 verdicts on
  source planted in memory. It takes far longer than the check, so it runs in `check:rust` and CI, not
  in the hook. "It holds, but a part of what is planted was not judged" is a note, not a failure.
- **Its `limits` are its own.** The floors sit a little under the measured numbers, so that one new
  file in an open folder does not fail them, and `imports` has none: it counts allowlists, and this
  policy mostly denies. Each ceiling above zero has its reason beside it.
- **`cargo xtask arch`** walks the tree with syn, reads `cargo metadata`, and prints `error[rule]: … --> file:line = help: <message>`. `[[uses]]` rules match every `use` leaf (groups, renames, globs expanded) **and every qualified path** in expressions, types, patterns and parseable macro bodies, `self::`/`super::` made crate-absolute and aliases expanded — a fully qualified path does not walk past them. Limits, accepted: a custom DSL macro, `include!`, `#[path]` and proc-macro output are unseen; a method call on a value of a denied type is not a path. `cargo xtask arch-facts [prefix]` prints what the parser reads per file — write a new `[[uses]]` rule against it, not against memory.
- **Every rule proves itself.** Every rule carries a `probe`; `arch` runs each against its own probe in memory first and stops if one does not refuse it. **`cargo xtask arch-probes`** is `lint:rules` and `lint:edges` together: it plants every probe in a fresh copy of `xtask/fixtures/workspace` and runs the whole pipeline (walk, `cargo metadata`, parse), runs the allowed table, runs cargo-deny's bans with the real `deny.toml`, then copies the real tree, requires it clean (slack included), and runs the real-tree edges. It fails if any rule selects nothing in the fixture (goodbones' "vacant"). Needs cargo-deny; takes a couple of minutes.
- **Slack** is `allowlist-slack`, ceiling 0: a crate-kind grant no crate of that kind uses fails `arch`. A kind whose every crate takes nothing yet counts as vacant, not slack. There is no baseline and no campaign: no carried debt.
- **omni-kit crates are external dependencies** (ADR-0048): a kind grants `omni-cqrs`, `omni-postgres`, … by name in `external`, and a `[[uses]]` rule names their paths (`omni_cqrs::**`). The rules cannot see inside them; omni-kit's own CI holds them. The fixture workspace stands `vendor/omni-*` stubs in for them.
- **A new module needs no policy edit** — its crates fall under the `{module}` kinds and folder rules as they appear. A new module _name_ needs one line per ban in `deny.toml` (cargo-deny matches exact names; `unused-wrapper` cannot be silenced, so the gate runs it at `--log-level error`).
- **Widening a grant** is an edit to `crates/architecture.toml` and to the crate's `cargo` entry in `crates/architecture.yaml`, in review, with the reason written in the `message`. Never relax a rule to make a build green; the module crates' allowlists are deliberately tight, the platform crates' generous.
- `pnpm lint:rust-architecture` = `cargo xtask arch && cargo deny --log-level error check`; `pnpm lint:rust-probes` = `cargo xtask arch-probes`; both run in `pnpm check:rust`, which `pnpm check:all` ends with.
