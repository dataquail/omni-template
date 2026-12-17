# ADR-0006: Typed CommandBus / QueryBus over per-module dispatch surfaces

- Status: Accepted; moved to omni-kit on 2026-12-17 by [ADR-0048](0048-omni-kit.md)
- Date: 2026-04-24

The decision and its history now live with the library that implements it:
[omni-kit ADR-0001](https://github.com/dataquail/omni-kit/blob/main/docs/adr/0001-typed-command-and-query-bus.md), and the crate is `omni-cqrs`.

A command or query is a typed message whose success and failure channels the bus keeps; a module publishes a `Dispatcher` over its own group, and a peer receives a `subset!` of it.
