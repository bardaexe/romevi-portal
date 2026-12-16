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

## Code layout

The API (`crates/api/src`) is in layers; a layer uses only those below it, and
`scripts/check-layers.py` checks it (with the size limits: a file at most 600 lines, a function
at most 60).

| Folder | What it holds |
| --- | --- |
| `app` | The router (where each feature is mounted), serving, the CLI, the housekeeping and the middleware. The only part that knows every feature. |
| `features/<name>` | One feature each: `mod.rs` (what others may use and its routes), `routes.rs` (the handlers), `store.rs` (its SQL; outside the features only `identity`, `app` and the signing key's store run SQL) and `model.rs` (what it reads and answers). |
| `identity` | Who is asking: sessions, launcher and release tokens, license keys, the audit log. |
| `platform` | What knows no feature: configuration, errors, rate limits, storage, mail, signing, pictures, HTTP plumbing. |
| `state.rs` | `AppState`: everything a request can reach, built in one place. |

A feature's housekeeping deletes (`CLEANUP`) and the paths it exempts from the CSRF check
(`CSRF_EXEMPT`) are its own constants; `app` collects them.

Two naming rules hold in both the API and the website. A number whose meaning isn't obvious is
a named constant with a short doc comment (`PASSWORD_MAX`, `LINK_LIFETIME`); for a hash, an
offset or a protocol value the comment also says where it comes from (an RFC, OWASP). And
names are written out (`server`, `error`, `record`, not `s`, `e`, `r`): only loop counters,
coordinates, `e` for an event in a handler, `a` and `b` in a comparator and `_` stay short.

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
python scripts/check-layers.py      # the layers and size limits
python scripts/check-licenses.py    # every file names its license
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

The website (`web/`) and the release scripts are source-available, not open source: they are
under the ROME VI Source-Available License 1.0 (`LICENSES/ROMEVI-1.0.md`). The API, its database
migrations, deployment files and docs are private: no license is granted for them. `LICENSE`
is the exact list; `NOTICE.md` lists the fonts and libraries and their terms, and the website's
Licenses page (`/licenses`) says what every part of ROME VI is licensed under and where the
source of each build is. Contributions: `CONTRIBUTING.md`.

"ROME VI" and its logos are not licensed. Game names, pictures and marks belong to their owners.
