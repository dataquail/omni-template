# `database`

This application's face of [omni-postgres](https://github.com/dataquail/omni-kit/tree/main/crates/omni-postgres)
(ADR-0048): it re-exports the pooled client, row decoding, the `DatabaseFailure` vocabulary and
its translation, the ambient transaction and `impl_from_row!` whole, so application crates name
`database::…` and never the driver. omni-postgres's README is the reference for all of them.
What this crate adds:

- **`rows::*`**, the shared read-model kernel: one struct per TypeScript `RowSchemas.*`, ids as
  `Uuid`, timestamps as `OffsetDateTime`, `wallet.balance` as `i64`. `EventOutboxRow` is
  omni-postgres's.
- **The migrations and the migrator bin** below, and **the test database** over them.

A query in an application crate translates its errors with `translate_database_errors` from here,
with no platform-infra in between.

## Migrations and the migrator

`migrations/NNNN_name.sql` are the TypeScript migrations 0001–0025, statement for statement,
then the Rust server's own (0026, the native host's `platform.event_queue`), embedded with `include_str!` (`migrator::MIGRATIONS`), so the binary is self-contained.

- `run_migrations(&db)` (omni-postgres's migrator over `MIGRATION_SET`) applies every migration above the recorded high-water mark, in id order,
  in **one** transaction under `LOCK TABLE … IN ACCESS EXCLUSIVE MODE`, and answers the
  `(id, name)`s it applied; a concurrent run that loses the race applies nothing.
- `reset_and_migrate(&db)` drops `MODULE_SCHEMAS` (`user`, `todos`, `wallet`, `auth`,
  `platform`, `organization`, `billing`) and the history table, then migrates.
- **History lives in `public.effect_sql_migrations`**, the TypeScript migrator's own table, with
  its exact columns (`migration_id integer primary key`, `created_at timestamptz default now()`,
  `name text`) and the same ids and names. A database either migrator migrated is up to date for
  the other, so cutover needed no baselining.
- `cargo run -p database --bin migrate -- migrate|reset [--test]` reads `DATABASE_URL`
  (`DATABASE_URL_TEST` with `--test`).

`pnpm db:migrate:app` / `db:migrate:test` / `db:reset` run the binary through
`scripts/migrate-app.mjs`, which reads the repo's `.env` beneath the process environment. The
binary refuses any argument it does not know, so `--test=false` fails instead of migrating
`DATABASE_URL`. Schema parity with the TypeScript migrator was checked by a `pg_dump` diff until
cutover deleted it.

## Test database

`database::testing` is omni-postgres's per-test database over this crate's `MIGRATION_SET`:

- `test_database()` / `test_pooled_database()` read `DATABASE_URL_TEST` and **panic** — the whole
  run fails — when it is unset, unreachable, or names a database without `test`. Each nextest run
  migrates one template database; each test process claims a slot cloned from it. Each call
  returns a fresh pool (a pool is bound to the runtime that opened its connections, and every
  `#[tokio::test]` has its own).
- `truncate(&db, &["user.users", …])` — schema-qualified tables only, `CASCADE`.

```bash
DATABASE_URL_TEST=postgres://postgres:postgres@localhost:5432/omni_test \
  cargo nextest run --workspace --all-features -E 'package(database)'
```
