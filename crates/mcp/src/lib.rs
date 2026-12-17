#![forbid(unsafe_code)]
//! `org-mcp` (ADR-0047): the CLI's endpoints as MCP tools over the client crate, so an agent and
//! `org` run the same authenticated requests. Served over stdio or streamable HTTP; an expected
//! failure is a tool result with `isError`, never a protocol error.

mod org_mcp_server;
mod transports;

pub use org_mcp_server::{CreateTodoArguments, OrgArguments, OrgMcpServer, TodoArguments};
pub use transports::{serve_session, serve_stdio, serve_streamable_http};

#[cfg(test)]
mod org_mcp_server_test;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod transports_test;
