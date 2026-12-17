# Running the native server on a VM

`omni-server` is the whole API in one process (ADR-0045): HTTP, the domain-event consumer and the
crons. It needs a Postgres and the identity Worker; nothing else.

## Build

```sh
pnpm build:native              # target/release-native/{omni-server,migrate}
docker build -t omni-server .  # or the image: distroless, non-root, both binaries
```

## Configure

The same variables as the Worker (see `.env.example`), read from the environment. Required:
`DATABASE_URL`, `IDENTITY_ISSUER`, `IDENTITY_CLIENT_ID`, `IDENTITY_CLIENT_SECRET`,
`SESSION_COOKIE_SECRET`, `STRIPE_SECRET_KEY`, `STRIPE_WEBHOOK_SECRET`, `STRIPE_PRICE_ID_DEFAULT`.
`PORT` defaults to 3001, `RUST_LOG` to `info`; `OTLP_URL` turns on trace export. A
`DATABASE_URL` with `sslmode=require` (Neon) connects over TLS.

## Run

Migrate before starting a new version; the migrator is idempotent.

```sh
migrate migrate && omni-server
```

With Docker:

```sh
docker run --rm --env-file /etc/omni/env --entrypoint /usr/local/bin/migrate omni-server migrate
docker run -d --name omni --restart unless-stopped --env-file /etc/omni/env -p 3001:3001 omni-server
```

With systemd, `/etc/systemd/system/omni.service`:

```ini
[Unit]
Description=omni-server
After=network-online.target
Wants=network-online.target

[Service]
EnvironmentFile=/etc/omni/env
ExecStartPre=/usr/local/bin/migrate migrate
ExecStart=/usr/local/bin/omni-server
Restart=on-failure
DynamicUser=yes
NoNewPrivileges=yes
ProtectSystem=strict
MemoryMax=128M

[Install]
WantedBy=multi-user.target
```

`systemctl stop` sends SIGTERM: the server stops accepting requests, finishes the ones in flight,
stops the consumer and the crons, and drains background work before it exits. `GET /healthz`
answers `ok` for a load balancer or an uptime check.

## More than one instance

Instances share the database safely: the consumer claims queue rows with `FOR UPDATE SKIP
LOCKED`, deliveries are deduplicated by `platform.event_deliveries`, and the outbox sweep and
session purge are idempotent. Every instance runs the crons; that costs a few cheap statements a
minute.
