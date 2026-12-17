# ADR-0021: Per-route authorization DSL (PolicyRegistry + ResourceResolverRegistry)

- Status: Accepted; moved to omni-kit on 2026-12-17 by [ADR-0048](0048-omni-kit.md)
- Date: 2026-05-19

The decision and its history now live with the library that implements it:
[omni-kit ADR-0003](https://github.com/dataquail/omni-kit/blob/main/docs/adr/0003-per-route-authorization-dsl.md), and the crate is `omni-authz`.

An endpoint asks `HasPermissions` about a resource and an action; policies and resource resolvers are contributed per module and registered once at the composition root.
