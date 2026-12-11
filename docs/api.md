# API

Base path `/api/v1`. JSON in and out. Errors are `{"error": {"code": "...", "message": "..."}}`
with a fitting status; `code` is stable, `message` is for people.

**Browser requests** authenticate with the `__Host-romevi_session` cookie and must send
`X-ROMEVI-CSRF: 1` on anything that is not a GET (see [security](security.md#cross-site-requests)).
**Game servers** send `Authorization: License <key>`. **Release tooling** sends
`Authorization: Bearer <PORTAL_RELEASE_TOKEN>`. **The launcher** sends
`Authorization: Bearer romevi_lt_…`, a token it gets by [signing in](#launcher--launcher); that
token works only on the launcher's endpoints, never on the browser API.

## Accounts — `/auth`

| Method | Path | |
| --- | --- | --- |
| POST | `/auth/register` | `{username, email, nickname, password}` → `201 {user}`, signed in, confirmation email sent |
| POST | `/auth/login` | `{login, password}`, login is the username or email → `{user}` |
| POST | `/auth/logout` | |
| GET | `/auth/me` | `{user}` or `{user: null}` |
| GET | `/auth/availability?username=&email=` | `{username: bool, email: bool}` (bloom filter, then the database) |
| POST | `/auth/email/verify` | `{token}` from the email link |
| POST | `/auth/email/resend` | signed in |
| POST | `/auth/password/forgot` | `{email}`, always 204 |
| POST | `/auth/password/reset` | `{token, password}`, ends every session |
| GET | `/auth/oauth/providers` | the providers that are configured |
| GET | `/auth/oauth/{google,discord,steam}/start?intent=login\|link` | redirects to the provider |
| GET | `/auth/oauth/{provider}/callback` | the provider redirects here |
| GET | `/auth/signup` | after a first provider sign-in: what the provider told us |
| POST | `/auth/signup` | `{username, nickname, email?, password?}` creates the account |

Usernames: 3–20 of `a-z 0-9 _`, case-insensitive. Usernames and emails are each unique on their
own. Passwords: 10–128 characters, not containing the username.

## Your account — `/account`

`PATCH /profile {nickname}` · `POST /email {email, password?}` · `POST /password {current_password?, new_password}` ·
`GET /identities` · `DELETE /identities/{provider}` · `GET /sessions` · `DELETE /sessions/{id}` ·
`DELETE /sessions/others` · `DELETE / {confirm: username, password?}` (deletes the account and everything in it).

## Servers — `/servers`

| Method | Path | |
| --- | --- | --- |
| GET | `/servers` | yours, with live status |
| POST | `/servers` | `{name, description?, tags?, listed?}` → `201 {server, license_key}`; the key is shown only here |
| GET/PATCH/DELETE | `/servers/{id}` | |
| POST | `/servers/{id}/license` | a new key; the old one stops at once and its lease ends |

Creating servers and assets needs a confirmed email or a linked provider account, and is limited
by the plan (`402 plan_limit`).

## Public — `/public` (no sign-in)

`GET /public/servers?q=&tag=&offset=&limit=` → `{total, servers: [...]}` (online and listed,
busiest first; cached 5 s) · `GET /public/servers/{id}` · `GET /public/stats` → `{servers, players}`.

## Game servers — `/game`

All with `Authorization: License <key>`.

| Method | Path | |
| --- | --- | --- |
| POST | `/game/session` | `{instance_id, port, hostname, game_mode, version, players, max_players}` → `{server_id, lease_seconds, heartbeat_seconds, max_players}`; `409 license_in_use` while another instance holds the key |
| POST | `/game/heartbeat` | `{instance_id, players, max_players}` every `heartbeat_seconds`; `409 lease_lost` means start a new session |
| POST | `/game/release` | `{instance_id}` on shutdown |
| GET | `/game/assets` | header `X-ROMEVI-Instance`; the newest version of each assigned asset |
| POST | `/game/assets/{version_id}/key` | `{instance_id, public_key}` (X25519, base64) → `{sealed_key}` |
| GET | `/game/assets/{version_id}/package` | header `X-ROMEVI-Instance`; the encrypted package (or a redirect to it) |

`instance_id` is a random UUID the server process makes once at startup. The listed address is
the address the request came from; `port` is the game port players connect to. `max_players` is
capped by the owner's plan.

**Opening an asset.** Make an X25519 key pair for the request, send its public key, then:

1. `sealed_key` = ephemeral public key (32 bytes) ‖ nonce (24) ‖ ciphertext. Shared secret =
   X25519(your private key, ephemeral public key). Key = HKDF-SHA256(salt = ephemeral public ‖
   your public, ikm = shared secret, info = `romevi-asset-key-1`, 32 bytes). Open with
   XChaCha20-Poly1305, associated data `romevi-asset-key:{version_id}`. The result is the package key.
2. The package = nonce (24) ‖ ciphertext; open with the package key, associated data
   `romevi-asset-package:{version_id}`. The result is a zip of the resource; its SHA-256 is the
   `sha256` from `/game/assets`.

## Assets — `/assets`

`GET /assets` · `POST /assets {name, description?}` · `GET/PATCH/DELETE /assets/{id}` ·
`POST /assets/{id}/versions` (multipart field `file`: a zip with `manifest.lua`) ·
`PUT /assets/{id}/servers {server_ids}`.

## Launcher — `/launcher`

Sign-in follows OAuth 2.0 for native apps (RFC 8252) with PKCE (S256):

1. The launcher makes a random `verifier` (43–128 characters), listens on
   `http://127.0.0.1:<port>/callback` and opens the website's
   `/launcher/authorize?challenge=<base64url(SHA-256(verifier))>&redirect=<that address>&state=<random>`.
2. The player signs in there (any method) and approves. The page calls
   `POST /launcher/authorize {challenge, redirect, state}` with the browser session and sends
   the browser to the returned `redirect`: the loopback address with `code` and `state`.
   Only `http://127.0.0.1:<port>/callback` and `http://[::1]:<port>/callback` (port 1024 and up)
   are taken (`invalid_redirect`).
3. The launcher checks `state` and calls `POST /launcher/token {code, verifier, redirect, device?}`
   → `{token, expires_at, user: {id, username, nickname, roles, trusted}}`. A code is good for
   five minutes and once; a wrong verifier or address gets `401 invalid_grant` and uses it up.

A launcher token lapses after 90 days without use (use extends it). Changing or resetting the
password, signing out everywhere else, and an admin disabling the account end every launcher
sign-in; an account keeps at most 20.

`GET /launcher/me` (launcher) · `POST /launcher/logout` (launcher) ·
`GET /launcher/signins` · `DELETE /launcher/signins/{id}` (browser: the account page's list).

## Benchmark — `/bench`

The community benchmark: [bench.md](bench.md) has the payload, the checks and how the numbers
are made.

- `POST /bench` (launcher) with a `bench-v2` payload as the body → `201 {id, row, replaced}`:
  `row` is where the session counts (`channel, build, gpu, n, pcs, level`). Refusals: a payload
  check's code (400), `excluded`, `untrusted`, `account-age`, `channel` (403), `duplicate` (409).
- `GET /bench/aggregate` → the published numbers (`v: 2`), with `ETag`; `If-None-Match` gets
  304. Public and cacheable; with a developer's launcher token it also has Dev.
- `GET /bench/schema` → the JSON Schema.
- `GET /bench/mine` · `DELETE /bench/mine` → `{removed}` (browser or launcher): what the account
  shared, and removing all of it.
- `PUT /bench/exclusions/{user_id}` → `{removed}` · `DELETE /bench/exclusions/{user_id}` (admin):
  remove an account's sessions and refuse its future ones, or allow them again.

## Plans, downloads, support, admin

- `GET /plans` · `GET /subscription` → `{plan, usage}`
- `GET /downloads` (newest per product and channel; `dev` only for the developer role) ·
  `GET /downloads/history?product=&channel=` · `GET /downloads/{id}` → `{url}`
- `POST /releases` (release token) `{product: launcher|build, channel, version, file_name, storage_key, size, sha256, notes?}`
  after uploading the file to `storage_key` · `DELETE /releases/{id}`
- `GET/POST /support/tickets` · `GET /support/tickets/{id}` · `POST /support/tickets/{id}/messages {body}` ·
  `POST /support/tickets/{id}/close` · `GET /support/staff/tickets?status=` (support role)
- `GET /admin/users?q=` · `PATCH /admin/users/{id} {roles?, plan_id?, disabled?}` · `PUT /admin/plans/{id}` (admin role)

`GET /api/health` answers 204 while the database does.
