# ROME VI Portal (Rage Online Modding Engine VI)

The website and API where ROME VI players and server owners manage their account, servers,
license keys, protected scripts (assets), subscription, downloads and support tickets. The
launcher and game servers use the same API: the launcher to sign in, for the server list and the
community benchmark, servers for their license.

| Folder | What it is |
| --- | --- |
| `crates/api` | The API (`portal-api`): Rust, axum, PostgreSQL. |
| `crates/obfuscator` | `romevi-obfuscator`: the Lua 5.4 obfuscator assets go through. |
| `migrations` | The database schema, applied by the API on start. |
| `web` | The portal website: React, TypeScript, Tailwind, Base UI. A static build. |
| `deploy` | Dockerfiles, `docker-compose.yml`, Caddyfile and `.env.example`. |
| `docs` | [API](docs/api.md), [community benchmark](docs/bench.md), [security design](docs/security.md), [deployment](docs/deploy.md). |

## Design

The website shares the launcher's look so the two feel like one product: the tokens, type, accent,
sidebar, nav and component rules come from the launcher's `docs/DESIGN.md` and `src/styles.css`
(in the vilauncher repo), and `web/src/index.css` repeats its tokens. When the launcher's design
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
cargo test                          # unit tests, Lua 5.4 differential tests, API end to end (real PostgreSQL)
cargo clippy --all-targets
cd web && npm test && npm run build
```

`ROMEVI_LUA_CORPUS=<folder> cargo test -p romevi-obfuscator -- --ignored corpus` obfuscates every
`.lua` file under a folder (a server's `resources`, say) and checks the result still compiles.

## CLI

```text
portal-api serve                          # default
portal-api migrate
portal-api grant-role <username> <developer|support|admin>
portal-api revoke-role <username> <role>
portal-api set-plan <username> <plan-id>
portal-api gen-master-key                 # prints a new PORTAL_MASTER_KEY
```

## How game servers use it

A server owner creates a server in the portal and gets a license key once. In `server.cfg`:

```cfg
set license_key "romevi_sk_..."
set portal_url "https://portal.romevi.net"
```

The server starts a lease, renews it every 30 seconds and releases it on shutdown. A key runs one
server at a time. While the lease lives, the server is in the public list (if listed) and can
fetch the assets assigned to it. See [docs/api.md](docs/api.md#game-servers).
