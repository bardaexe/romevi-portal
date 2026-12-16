# ROME VI Portal (Rage Online Modding Engine VI)

The website and API where ROME VI players and server owners manage their account, servers,
license keys, scripts (assets), subscription, downloads and support tickets. The launcher and
game servers use the same API: the launcher signs in through the portal's own OAuth 2.0 server
and uses it for the server list and the community benchmark; servers use it for their license
and assets. Accounts sign in with a password; there is no third-party sign-in.

| Folder | What it is |
| --- | --- |
| `crates/api` | The API (`portal-api`): Rust, axum, PostgreSQL. |
| `migrations` | The database schema, applied by the API on start. |
| `web` | The portal website: React, TypeScript, Tailwind, Base UI. A static build. |
| `deploy` | Dockerfiles, `docker-compose.yml`, Caddyfile and `.env.example`. |
| `docs` | [API](docs/api.md), [community benchmark](docs/bench.md), [player telemetry](docs/telemetry.md), [security design](docs/security.md), [deployment](docs/deploy.md). |

## Design

The website shares the launcher's look so the two feel like one product: the tokens, type, accent,
sidebar, nav and component rules come from the launcher's `docs/DESIGN.md` and `src/styles.css`
(in the romevi-client repo), and `web/src/index.css` repeats its tokens. When the launcher's design
changes, change the portal with it.

## Run it locally

Needs Rust (stable) and Node 22+. No PostgreSQL or Docker needed: the dev runner downloads
PostgreSQL once and keeps its data in `target/`.

```sh
cargo run -p romevi-portal-api --example dev    # API on http://127.0.0.1:8080
cd web && npm install && npm run dev  # portal on http://localhost:5173
```

In development, emails are not sent: they appear in the API's log with their links. Give yourself
a role with the CLI (against the dev database, `postgres://postgres:dev@localhost:54329/portal`):

```sh
PORTAL_DATABASE_URL=postgres://postgres:dev@localhost:54329/portal cargo run -p romevi-portal-api -- grant-role <username> admin
```

## Test

```sh
cargo test                          # unit tests and the API end to end (real PostgreSQL)
cargo clippy --all-targets
cd web && npm test && npm run build
```

The API's tests read the documentation (MCP server, catalog search) from a romevi-docs checkout
beside this one (`../romevi-docs`), or from `PORTAL_DOCS_DIR`. The documentation itself, its
sync and catalog scripts and the docs site live in romevi-docs, served at https://docs.romevi.net;
the API reads it from there ([docs/deploy.md](docs/deploy.md#documentation-docsromevinet)).

## CLI

```text
portal-api serve                          # default
portal-api migrate
portal-api grant-role <username> <developer|support|admin>
portal-api revoke-role <username> <role>
portal-api set-plan <username> <plan-id>
```

## How game servers use it

A server owner creates a server in the portal and gets a license key once. In `server.cfg`:

```cfg
set license_key "romevi_sk_..."
set portal_url "https://portal.romevi.net"
```

The server starts a lease, renews it every 30 seconds and releases it on shutdown. A key runs one
server at a time. While the lease lives, the server can fetch the assets assigned to it, and it
is in the public list if it is listed and the portal can reach it from the internet (it checks
the server's port about once a minute, over QUIC on UDP with the server key it reported pinned;
the owner's page says why when it cannot). See [docs/api.md](docs/api.md#game-servers).

## License

The portal, its website and its API, is free software: you can redistribute it and/or modify it
under the terms of the GNU General Public License as published by the Free Software Foundation,
either version 3 of the License, or (at your option) any later version. See `LICENSE`. The names
"ROME VI" and "Rage Online Modding Engine VI" and the ROME VI logos are not covered by the GPL:
see `TRADEMARKS.md`. `LICENSE-EXCEPTION.md` adds a permission under section 7 of the GPL to combine
the website with the two non-free libraries it uses (Stream's chat library and Vercel BotID). The
website's Licenses page (`/licenses`) says where the source of every
part of ROME VI is. Contributions: `CONTRIBUTING.md`.

## Credits

`NOTICE.md` credits the fonts, libraries and services the portal is built with; the Licenses page
credits everyone whose work is in ROME VI. Game names, pictures and marks belong to their owners.
