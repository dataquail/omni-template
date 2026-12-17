#!/usr/bin/env node
// Runs the Rust `org` and `org-mcp` binaries (ADR-0047) the way a user does, so a binary that
// cannot start, parse its arguments or answer an MCP `initialize` fails CI.
import { spawn, spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const EXE = process.platform === "win32" ? ".exe" : "";
const CLI = join(ROOT, `target/debug/org${EXE}`);
const MCP = join(ROOT, `target/debug/org-mcp${EXE}`);

// No keychain, no browser and no server: what the binaries must survive on a CI runner.
const env = { ...process.env, NO_BROWSER: "1", APP_API_URL: "http://127.0.0.1:9" };

const fail = (message) => {
  console.error(`✗ ${message}`);
  process.exit(1);
};

const cli = spawnSync(CLI, ["--help"], { encoding: "utf8", env });
if (cli.status !== 0 || !cli.stdout.includes("Usage:")) {
  fail(`org --help exited ${cli.status}\n${cli.stderr}`);
}
console.log("✓ org --help");

const offline = spawnSync(CLI, ["--json", "orgs", "list"], {
  encoding: "utf8",
  env: { ...env, APP_API_TOKEN: "pat_smoke" },
});
if (offline.status !== 1 || !offline.stderr.includes("Could not reach the server")) {
  fail(`org orgs list against no server exited ${offline.status}\n${offline.stderr}`);
}
console.log("✓ org orgs list fails cleanly with no server");

const initialize = {
  jsonrpc: "2.0",
  id: 1,
  method: "initialize",
  params: {
    protocolVersion: "2025-06-18",
    capabilities: {},
    clientInfo: { name: "smoke-bins", version: "0" },
  },
};

const mcp = spawn(MCP, [], { stdio: ["pipe", "pipe", "pipe"], env });
let stdout = "";
let stderr = "";
const timer = setTimeout(() => {
  mcp.kill();
  fail(`org-mcp did not answer initialize within 10s\n${stderr}`);
}, 10_000);

mcp.stderr.on("data", (chunk) => {
  stderr += chunk;
});
mcp.stdout.on("data", (chunk) => {
  stdout += chunk;
  const line = stdout.split("\n").find((candidate) => candidate.includes('"id":1'));
  if (line === undefined) return;
  clearTimeout(timer);
  mcp.kill();
  if (!line.includes('"result"')) fail(`org-mcp answered initialize with an error\n${line}`);
  console.log("✓ org-mcp initialize");
});
mcp.on("exit", (code) => {
  if (!stdout.includes('"id":1')) {
    clearTimeout(timer);
    fail(`org-mcp exited ${code} before answering initialize\n${stderr}`);
  }
});
mcp.stdin.write(`${JSON.stringify(initialize)}\n`);
