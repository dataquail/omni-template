#!/usr/bin/env node
// The lint rules run through oxlint's JS plugin system, which is alpha, and the architecture
// policy through `goodbones check` (ADR-0049). The failure mode that matters is not a
// crash but a rule going silently vacuous — still configured, still "passing",
// enforcing nothing. A clean run cannot distinguish that from a clean codebase.
//
// So each rule gets a probe: a file that violates it, written to the path its
// globs actually match, linted, and asserted on. A rule that stops firing fails
// this script loudly instead of quietly disarming an ADR.

import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";

const repoRoot = process.cwd();

// A goodbones probe names its rule as `check --json` prints it, or `unresolved` for an import
// that resolves to nothing, or `unparsed` for a file it cannot read.
/** @type {Array<{rule: string, file: string, source: string, message?: string, linter?: "eslint" | "goodbones"}>} */
const PROBES = [
  {
    // The surface family: what a file may export. A default export where the
    // manifest admits none, and a star re-export where it admits none.
    linter: "goodbones",
    rule: "identity/surface-0",
    file: "packages/identity/src/zzprobe-default.ts",
    source: "const probe = 1;\nexport default probe;\n",
  },
  {
    linter: "goodbones",
    rule: "web/test/fixtures/surface-0",
    file: "packages/web/test/fixtures/zzprobe-star.ts",
    source: 'export * from "./zzprobe-star-target";\n',
  },
  {
    rule: "local/no-array-push-spread",
    file: "packages/identity/src/zzprobe-push.ts",
    source:
      "const items: Array<number> = [];\nconst target: Array<number> = [];\ntarget.push(...items);\n\nexport const probe = target;\n",
  },
  {
    linter: "goodbones",
    rule: "no-effect-namespace-imports",
    file: "packages/identity/src/zzprobe-effect-ns.ts",
    source: 'import { Effect } from "effect";\n\nexport const probe = Effect;\n',
  },
  {
    // The effecttsgo rules exist only while `effect-tsgo patch --oxlint` is
    // applied to the oxlint binary, and that patch is reapplied by `prepare` on
    // every install. This probe is what catches a reinstall that silently
    // dropped it.
    rule: "effecttsgo/floating-effect",
    file: "packages/identity/src/zzprobe-floating-effect.ts",
    source:
      'import * as Effect from "effect/Effect";\n\n' +
      "export const probe = (): void => {\n" +
      '  Effect.log("dropped");\n' +
      "};\n",
  },
  {
    // The jsPlugins load by path or package; a plugin that fails to load takes
    // every rule it ships with it, so one probe per plugin.
    rule: "effect/noTernary",
    file: "packages/identity/src/zzprobe-no-ternary.ts",
    source: "export const probe = (flag: boolean): number => (flag ? 1 : 2);\n",
  },
  {
    rule: "effect-oxc/no-js-extension-imports",
    file: "packages/identity/src/zzprobe-js-extension.ts",
    source: 'export { probe } from "./zzprobe-target.js";\n',
  },
  {
    rule: "anti-slop/no-reflect-get",
    file: "packages/identity/src/zzprobe-reflect-get.ts",
    source:
      'export const probe = (owner: { readonly a: number }): number => Reflect.get(owner, "a");\n',
  },
  {
    rule: "anti-slop-effect/no-manual-tag-comparison",
    file: "packages/identity/src/zzprobe-manual-tag.ts",
    source:
      'export const probe = (value: { readonly _tag: "A" | "B" }): boolean => value._tag === "A";\n',
  },
  {
    rule: "local/no-deep-relative-imports",
    file: "packages/web/features/zzprobe/deep/probe.view-model.ts",
    source:
      'import { probe as p } from "../../../services/format/probe";\n\nexport const probe = p;\n',
  },
  {
    rule: "local/no-relative-import-outside-package",
    file: "packages/identity/src/zzprobe-outside-pkg.ts",
    source:
      'import { probe as p } from "../../contracts/src/index.js";\n\nexport const probe = p;\n',
  },
  {
    // goodbones reads a Svelte component's script blocks; these two
    // prove both families reach a `.svelte` file: a component without its story,
    // and one that imports the web app.
    linter: "goodbones",
    rule: "components/primitives/*.svelte/requires",
    file: "packages/components/primitives/zzprobe-parity.svelte",
    source: '<script lang="ts">\n  const probe = 1;\n</script>\n\n<span>{probe}</span>\n',
  },
  {
    linter: "goodbones",
    rule: "components/primitives/imports",
    file: "packages/components/primitives/zzprobe-web.svelte",
    source:
      '<script lang="ts">\n  import { probe } from "../../web/test/setup";\n</script>\n\n<span>{probe}</span>\n',
  },
  {
    linter: "goodbones",
    rule: "web/features/{feature}/*.view-model.ts/requires",
    file: "packages/web/features/zzprobe/parity.view-model.ts",
    source: "export const probeAtom = null;\n",
  },
  {
    // An import nobody can resolve is an import no rule can police, so the
    // resolver failing open would disarm every rule at once without changing a
    // single line of config.
    linter: "goodbones",
    rule: "unresolved",
    file: "packages/identity/src/zzprobe-unresolved.ts",
    source: 'import { probe } from "@org/definitely-not-a-real-package";\n\nexport { probe };\n',
  },
  {
    // An identity file that names Alchemy also breaks identity's own allowlist, so
    // each of these names the repo-wide deny that has to refuse it. Alchemy is
    // installed only under @org/infra, so the probe reaches it by path — the
    // rule matches the resolved file, whatever the specifier.
    linter: "goodbones",
    rule: "repo/deny-3",
    file: "packages/identity/src/zzprobe-alchemy.ts",
    source:
      'import * as Alchemy from "../../infra/node_modules/alchemy/lib/index.js";\n\nexport const probe = Alchemy;\n',
  },
  {
    linter: "goodbones",
    rule: "repo/deny-5",
    file: "packages/infra/src/zzprobe-better-auth.ts",
    source:
      'import { betterAuth } from "../../identity/node_modules/better-auth/dist/index.mjs";\n\nexport const probe = betterAuth;\n',
  },
  {
    linter: "goodbones",
    rule: "repo/deny-10",
    file: "packages/identity/src/zzprobe-workers.ts",
    source: 'import { env } from "cloudflare:workers";\n\nexport const probe = env;\n',
  },
  {
    linter: "goodbones",
    rule: "repo/deny-7",
    file: "packages/components/providers/zzprobe-bits.svelte",
    source:
      '<script lang="ts">\n  import { Label } from "bits-ui";\n</script>\n\n<Label.Root>probe</Label.Root>\n',
  },
  {
    // The prop surface, read out of a Svelte component's module script.
    linter: "goodbones",
    rule: "components/members-0",
    file: "packages/components/patterns/zzprobe-members.svelte",
    source:
      '<script module lang="ts">\n  export type ZzProbeProps = { readonly class?: string };\n</script>\n\n<span>probe</span>\n',
  },
  {
    // oxlint cannot see a Svelte template, so these run through ESLint
    // (ADR-0036): a pattern painting a raw element, a class, and a style.
    linter: "eslint",
    rule: "svelte/no-restricted-html-elements",
    file: "packages/components/patterns/zzprobe-element.svelte",
    source: "<div>probe</div>\n",
  },
  {
    linter: "eslint",
    rule: "no-restricted-syntax",
    message: "A class or a style handed to an element from a screen",
    file: "packages/components/patterns/zzprobe-class.svelte",
    source:
      '<script lang="ts">\n  import Stack from "../primitives/stack.svelte";\n</script>\n\n<Stack class="p-4" />\n',
  },
  {
    linter: "eslint",
    rule: "svelte/no-inline-styles",
    file: "packages/components/patterns/zzprobe-style.svelte",
    source: '<span style="color: red">probe</span>\n',
  },
  {
    // The SvelteKit app's MVVM (ADR-0037), read out of script blocks: a View
    // holding state, a View reaching past its ViewModel, a ViewModel running an
    // Effect by hand, and a file in features/ with no view-tier stereotype.
    linter: "goodbones",
    rule: "web/features/{feature}/*.view.svelte/members-0",
    file: "packages/web/features/zzprobe/probe.view.svelte",
    source: '<script lang="ts">\n  let count = $state(0);\n</script>\n\n{count}\n',
  },
  {
    linter: "goodbones",
    rule: "web/features/{feature}/*.view.svelte/imports",
    file: "packages/web/features/zzprobe/reach.view.svelte",
    source:
      '<script lang="ts">\n  import { apiTransportAtom } from "@/services/atom/api-transport.shared";\n  const probe = apiTransportAtom;\n</script>\n\n{String(probe)}\n',
  },
  {
    // A `>` inside an attribute does not end the script tag.
    linter: "goodbones",
    rule: "web/features/{feature}/*.view.svelte/members-0",
    file: "packages/web/features/zzprobe/generic.view.svelte",
    source:
      '<script lang="ts" generics="Row extends Record<string, unknown>">\n  let count = $state(0);\n</script>\n\n{count}\n',
  },
  {
    // No rule sees into a file that does not parse, so the check has to name it.
    linter: "goodbones",
    rule: "unparsed",
    file: "packages/web/features/zzprobe/broken.view-model.ts",
    source: "export const probe = {;\n",
  },
  {
    linter: "goodbones",
    rule: "web/features/{feature}/*.view-model.ts/members-0",
    file: "packages/web/features/zzprobe/probe.view-model.ts",
    source:
      'import * as Effect from "effect/Effect";\n\nexport const probe = Effect.runPromise(Effect.void);\n',
  },
  {
    linter: "goodbones",
    rule: "web/features/layout",
    file: "packages/web/features/zzprobe-untiered.ts",
    source: "export const probe = 1;\n",
  },
  {
    // The same markup rules as the library's patterns, on the app's Views and routes.
    linter: "eslint",
    rule: "svelte/no-restricted-html-elements",
    file: "packages/web/features/zzprobe/element.view.svelte",
    source: "<div>probe</div>\n",
  },
  {
    linter: "eslint",
    rule: "no-restricted-syntax",
    message: "A class or a style handed to an element from a screen",
    file: "packages/web/src/routes/zzprobe/+page.svelte",
    source:
      '<script lang="ts">\n  import Stack from "@org/components/primitives/stack.svelte";\n</script>\n\n<Stack class="p-4" />\n',
  },
  {
    // Circularity is the one dependency-cruiser rule with no per-file
    // equivalent; oxlint's own rule replaced it, so it needs the same proof.
    rule: "import/no-cycle",
    file: "packages/identity/src/zzprobe-cycle-a.ts",
    source: 'import { b } from "./zzprobe-cycle-b.js";\n\nexport const a = () => b;\n',
  },
  {
    rule: "import/no-cycle",
    file: "packages/identity/src/zzprobe-cycle-b.ts",
    source: 'import { a } from "./zzprobe-cycle-a.js";\n\nexport const b = () => a;\n',
  },
];

// Every folder of a probe path that did not already exist.
const foldersOf = (file) => {
  const folders = [];
  const segments = path.dirname(file).split("/");
  for (let depth = segments.length; depth > 0; depth -= 1) {
    const folder = segments.slice(0, depth).join("/");
    if (existsSync(path.join(repoRoot, folder))) break;
    folders.push(folder);
  }
  return folders;
};

const written = [];
// Folders the probes created. Removed after the files, deepest first — an empty
// stray folder is invisible to git and to the taxonomy rule, so left behind it
// accumulates silently.
const createdFolders = new Set();
const cleanup = () => {
  for (const file of written.toReversed()) {
    rmSync(path.join(repoRoot, file), { force: true });
  }
  for (const folder of [...createdFolders].sort((a, b) => b.length - a.length)) {
    // Recursive is safe and deliberate: these are folders that did not exist
    // before this run, so everything in them is the run's own.
    rmSync(path.join(repoRoot, folder), { force: true, recursive: true });
  }
};

process.on("exit", cleanup);
process.on("SIGINT", () => process.exit(130));

for (const probe of PROBES) {
  const absolute = path.join(repoRoot, probe.file);
  for (const folder of foldersOf(probe.file)) createdFolders.add(folder);
  mkdirSync(path.dirname(absolute), { recursive: true });
  writeFileSync(absolute, probe.source);
  written.push(probe.file);
}

const oxlintProbes = PROBES.filter((probe) => probe.linter === undefined);
const eslintProbes = PROBES.filter((probe) => probe.linter === "eslint");

let output = "";
try {
  output = execFileSync("npx", ["oxlint", "--format=json", ...oxlintProbes.map((p) => p.file)], {
    cwd: repoRoot,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
} catch (error) {
  // oxlint exits non-zero because the probes are violations. That is the point.
  output = typeof error.stdout === "string" ? error.stdout : "";
}

const diagnostics = (JSON.parse(output || '{"diagnostics":[]}').diagnostics ?? []).map((d) => ({
  rule: (d.code ?? "").replace(/^(.+?)\((.+)\)$/, "$1/$2"),
  file: (d.filename ?? d.labels?.[0]?.filename ?? "").replace(/^\.\//, ""),
  message: d.message ?? "",
}));

let eslintOutput = "";
try {
  eslintOutput = execFileSync(
    "npx",
    ["eslint", "--format=json", ...eslintProbes.map((p) => p.file)],
    {
      cwd: repoRoot,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    },
  );
} catch (error) {
  eslintOutput = typeof error.stdout === "string" ? error.stdout : "";
}

for (const result of JSON.parse(eslintOutput || "[]")) {
  for (const message of result.messages) {
    diagnostics.push({
      rule: message.ruleId ?? "",
      file: path.relative(repoRoot, result.filePath),
      message: message.message,
    });
  }
}

// A policy that does not load exits 1, as one that found the probes does. Only the
// report tells them apart, and no report must never read as "no findings".
const checkArchitecture = () => {
  const { error, status, stderr, stdout } = spawnSync(
    path.join(repoRoot, "node_modules/.bin/goodbones"),
    ["check", "packages", "--json"],
    {
      cwd: repoRoot,
      encoding: "utf8",
      env: { ...process.env, ARCHITECTURE_CONFIG: "architecture.yaml" },
      maxBuffer: 64 * 1024 * 1024,
    },
  );
  try {
    const report = JSON.parse(stdout);
    const lists = [report.violations, report.unresolved, report.unparsed];
    if (lists.every((list) => Array.isArray(list))) return report;
  } catch {
    // Not a report: refused below, with what goodbones said.
  }
  process.stderr.write(
    `goodbones check did not run (exit ${status}), so no architecture probe was judged:\n${error?.message ?? stderr}\n`,
  );
  process.exit(1);
};

const architecture = checkArchitecture();
for (const { file, message, ruleName } of architecture.violations) {
  diagnostics.push({ rule: ruleName, file, message });
}
for (const { detail, file } of architecture.unresolved) {
  diagnostics.push({ rule: "unresolved", file, message: detail });
}
for (const file of architecture.unparsed) {
  diagnostics.push({ rule: "unparsed", file, message: "" });
}

const results = PROBES.map((probe) => ({
  rule: probe.rule,
  fired: diagnostics.some(
    (d) =>
      d.rule === probe.rule &&
      d.file === probe.file &&
      (probe.message === undefined || d.message.includes(probe.message)),
  ),
}));

const width = Math.max(...results.map((r) => r.rule.length));
for (const { fired, rule } of results) {
  process.stdout.write(
    `  ${fired ? "✓" : "✗"}  ${rule.padEnd(width)}  ${fired ? "fires" : "SILENT — rule is vacuous"}\n`,
  );
}

const silent = results.filter((r) => !r.fired);
if (silent.length > 0) {
  process.stderr.write(
    `\n${silent.length} of ${results.length} rules did not fire on a known violation.\n` +
      "A configured rule that reports nothing enforces nothing. Fix the rule or its config.\n",
  );
  process.exitCode = 1;
} else {
  process.stdout.write(`\nAll ${results.length} rules fire on a known violation.\n`);
}
