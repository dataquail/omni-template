# `mcp`: the `org-mcp` server

A [Model Context Protocol](https://modelcontextprotocol.io) server that exposes the CLI's endpoints
as tools, so an MCP client (Claude Desktop, an IDE agent) can manage organizations and todos. It
runs over the `client` crate, the same one `org` uses (ADR-0047), so a tool call and an `org`
command send the same authenticated request.

## Tools

| Tool                 | Arguments         | Effect                          |
| -------------------- | ----------------- | ------------------------------- |
| `list_organizations` | —                 | List the caller's organizations |
| `list_todos`         | `orgId`           | List an org's todos             |
| `create_todo`        | `orgId`, `title`  | Create a todo                   |
| `complete_todo`      | `orgId`, `todoId` | Mark a todo done                |
| `remove_todo`        | `orgId`, `todoId` | Delete a todo                   |

Expected failures (not authenticated, todo not found, server unreachable) come back as a tool
result with `isError: true` and a readable message, not as a protocol error.

## Authentication and transport

The bearer token is resolved on every call: `APP_API_TOKEN`, else the token `org auth login` stored
in the OS keychain.

- `--transport http` (the default, or `APP_TRANSPORT=http`) calls the server at `APP_API_URL`
  (default `http://localhost:3001`).
- `--transport in-process` composes the application in this process over `DATABASE_URL`. It reads
  the server's own environment (`IDENTITY_*`, `SESSION_COOKIE_SECRET`, `STRIPE_*`).

## Run

```bash
cargo build --release --bin org-mcp
APP_API_TOKEN=pat_… APP_API_URL=https://your-server target/release/org-mcp        # stdio
APP_API_TOKEN=pat_… target/release/org-mcp --http 127.0.0.1:8808                  # http://127.0.0.1:8808/mcp
```

On stdio, stdout is the JSON-RPC channel and diagnostics go to stderr. The streamable HTTP
transport accepts only `localhost`, `127.0.0.1` and `::1` as the `Host` header.

### MCP client launch config

```jsonc
{
  "mcpServers": {
    "org": {
      "command": "/abs/path/to/repo/target/release/org-mcp",
      "env": { "APP_API_TOKEN": "pat_…", "APP_API_URL": "https://your-server" },
    },
  },
}
```
