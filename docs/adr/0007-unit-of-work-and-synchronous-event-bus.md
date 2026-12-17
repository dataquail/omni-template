# ADR-0007: Unit of work, nested savepoints, and two-bus domain events

- Status: Accepted; moved to omni-kit on 2026-12-17 by [ADR-0048](0048-omni-kit.md)
- Date: 2026-04-24

The decision and its history now live with the library that implements it:
[omni-kit ADR-0002](https://github.com/dataquail/omni-kit/blob/main/docs/adr/0002-unit-of-work-and-synchronous-event-bus.md), and the crate is `omni-unit-of-work`.

A command handler wraps its body once in the unit of work; a nested run is a savepoint; the subscription, not the publisher, picks immediate, durable after-commit or streamed delivery.
