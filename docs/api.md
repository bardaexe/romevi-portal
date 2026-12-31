# API

Base path `/api/v1`. JSON in and out. Errors are `{"error": {"code": "...", "message": "..."}}`
with a fitting status; `code` is stable, `message` is for people.

**Browser requests** authenticate with the `__Host-romevi_session` cookie and must send
`X-ROMEVI-CSRF: 1` on anything that is not a GET (see [security](security.md#cross-site-requests)).
**Game servers** send `Authorization: License <key>`. **Release tooling** sends
`Authorization: Bearer <PORTAL_RELEASE_TOKEN>`. **The launcher** sends
`Authorization: Bearer romevi_at_…`, an access token it gets through the portal's
[OAuth 2.0 server](#oauth-20--oauth); it works only on the launcher's endpoints, never on the
browser API. **The game** sends its player's telemetry with a telemetry token the launcher gets
for it ([telemetry](#telemetry--telemetry)).

## Accounts — `/auth`

| Method | Path | |
| --- | --- | --- |
| POST | `/auth/register` | `{username, email, nickname, password, adult: true}` → `201 {user}`, signed in, confirmation email sent; without `adult: true` → `400 age_not_confirmed` |
| POST | `/auth/login` | `{login, password}`, login is the username or email → `{user}` |
| POST | `/auth/logout` | |
| GET | `/auth/me` | `{user}` or `{user: null}` |
| GET | `/auth/availability?username=&email=` | `{username: bool, email: bool}` (bloom filter, then the database) |
| POST | `/auth/email/verify` | `{token}` from the email link |
| POST | `/auth/email/resend` | signed in |
| POST | `/auth/password/forgot` | `{email}`, always 204 |
| POST | `/auth/password/reset` | `{token, password}`, ends every session |

Usernames: 3–20 of `a-z 0-9 _`, case-insensitive. Usernames and emails are each unique on their
own. Passwords: 10–128 characters, not containing the username.

ROME VI is for people 18 and older. Sign-up needs `adult: true`, the person's "I am 18 or
older"; no birth date is asked. The account keeps when it was given (`adult_confirmed_at`, not
sent to clients); accounts made before the question have none and work as before.

## Your account — `/account`

`PATCH /profile {nickname?, about?}` (about: at most 1000 characters) · `PUT /privacy {show_about, show_servers, show_assets, friend_requests, messages}` (see Profiles) · `POST /email {email, password?}` · `POST /password {current_password, new_password}` · `POST /confirm {password}` ·
`GET /sessions` · `DELETE /sessions/{id}` ·
`DELETE /sessions/others` · `DELETE / {confirm: username, password?}` (deletes the account and everything in it).

`POST /confirm` confirms the browser session with the password → `{confirmed_until}`, 15 minutes from now; actions
that need it answer `403 confirmation_needed` without it (see [Server panel](#server-panel--serversidpanel)). It
ends with the session and with a changed password. An account without a password (from the time of outside
sign-ins) gets `403 no_password` here and wherever a password is asked for: the link of `POST /auth/password/forgot`
sets one.

The launchers signed in to the account: `GET /launchers` → `[{id, device, created_at, last_seen_at}]`
· `DELETE /launchers/{id}` (signs that launcher out). Also answered at their first paths,
`/launcher/signins` (see [Launcher](#launcher--launcher)).

The servers a player shares profile fields with: `GET /profile-shares` · `PUT
/profile-shares/{server}` · `POST /profile-shares/{server}/ask-again` (see
[Profile sharing](#profile-sharing)).

Profile picture: `POST /avatar` (multipart `file`: PNG, JPEG, WebP or GIF, at most 4 MB; needs a
confirmed email) → the account · `DELETE /avatar` → the account. The picture is cropped to the
centre square, turned upright and drawn again as a 256×256 PNG (no metadata survives). The
account's `avatar_url` is its address, `/api/v1/public/avatars/{user id}/{tag}`: a new tag with
every change, so it is cached for a year.

## Servers — `/servers`

| Method | Path | |
| --- | --- | --- |
| GET | `/servers` | yours, with live status |
| POST | `/servers` | `{name, listed?, project_test?}` → `201 {server, license_key}`; the key is shown only here. `project_test`: see [Project test servers](#project-test-servers) |
| GET/PATCH/DELETE | `/servers/{id}` | PATCH `{name?, description?, tags?, region?, details?, listed?}` |
| POST | `/servers/{id}/license` | a new key; the old one stops at once and its lease ends (deleting the server stops its key the same way; an API instance whose notification connection to the database is down stops it within a minute) |
| POST / DELETE | `/servers/{id}/pictures/{icon\|banner}` | multipart `file` (PNG, JPEG, WebP or GIF, at most 4 MB; needs a confirmed email) / remove; answers the server |

Creating servers and assets needs a confirmed email or a linked provider account. An account can
have 10 servers (`409 quota_reached`); the cap is free and the same for everyone (`GET /quotas`).

The owner sets everything players see here: `name` (the name in the list), `description` (up to
500 characters), `tags` (up to 8), `region` (a country's ISO 3166-1 two-letter code, any case, or
empty), `details` (up to 12 `{label, value}`, 32 and 200 characters) and the pictures (`icon`, the
logo, drawn again as a 192×192 PNG; `banner`, a 1500×300 JPEG; each cropped from its centre).
Text is checked as anywhere else shown to players: no control or direction-changing characters.
A server answers with `region`, `details`, `icon_url` and `banner_url`, and `hostname`, the name
in the running server's server.toml, which is shown to the owner only.

It also says whether players can reach it: `reachable` (online, and the portal got through to it
from the internet in the last three minutes; only then is it in the public list), `reachable_at`
(the last successful check, or null) and `probe_error` (why the last check failed: `timed out`,
`no answer on UDP`, `identity mismatch`, `refused`, `unreachable`, `connection reset`, `closed
without answering`, `not a ROME VI server`, `private address` or `waiting for the relay`; null
when it succeeded). Both are null while the server is offline. See [Reachability](#reachability).
`relayed` is true while the server runs behind its owner's relay: `address` and `port` are then
the relay's, null while it waits for one ([Behind a relay](#behind-a-relay)). `key` is the running
server's key as it reported it (see [Server keys](#server-keys)); null while offline and for
servers older than session protocol 17.

## Server panel — `/servers/{id}/panel`

A server's owner, and the people they add, control the server from its page. The server holds a request
open here and takes orders with it ([Panel link](#panel-link)); a browser's order waits for its answer.

| Method | Path | |
| --- | --- | --- |
| GET | `/servers/shared` | servers others shared with you: `[{id, name, owner, rights, online}]` |
| GET | `/servers/{id}/panel` | `{id, name, owner, rights, server, keeper}`; `server` and `keeper` are null while that part is not linked, else `{current, allowed, statistics, state}`: `current` false for a form of orders this portal does not speak, `allowed` the rights the owner's server.toml gives the portal, `state` what the part says of itself (null without the right `view`) |
| POST | `/servers/{id}/panel/orders` | `{kind, args}` → `{result}`. At most 1 MB; answered within 30 s |
| GET / POST | `/servers/{id}/panel/people` | the people (owner only) / `{username, rights}` adds one; both answer the list. At most 50 |
| PUT / DELETE | `/servers/{id}/panel/people/{user}` | `{rights}` / remove; anyone may remove themselves |
| GET | `/servers/{id}/panel/log?before=` | 50 actions, newest first, before the line `before`: `[{id, username, action, target, outcome, created_at}]` |
| GET / DELETE | `/servers/{id}/panel/figures?days=` | the sums by hour (up to 7 days) or by day (up to 400), UTC / delete them all (owner only) |

Rights: `view`, `players`, `whitelist`, `resources`, `console`, `settings`, `power`, `backups`, `setup`. The part of `kind`
before the dot says which one an order needs (`files` and `secrets` need `settings`, `profiler` needs
`resources` but `profiler.read`, a recording's file, `settings`, `server` needs `view`). A server that is not yours and not shared with you is `404`.

The session must be confirmed (`POST /account/confirm`) for `files.write`, `secrets.set`, `setup.upload`,
`setup.apply`, `console.run`, `backups.read`, `backups.restore` and `backups.remove`, and for adding, changing and
removing people (not for leaving): else `403 confirmation_needed`, and nothing was done. Each piece of a download or
an upload is asked on its own.

An order's own errors: `400 unknown_order`, `403 right_missing`, `403 confirmation_needed`, `403 no_password`, `503 server_away` (not linked), `503
no_answer` (it may still have been carried out), and `409` with the server's own code: `bad_order`,
`not_allowed`, `unavailable` (that server cannot do it), `missing`, `failed`, `changed` (the file changed
meanwhile). In the log, `outcome` is `done`, one of these, or `given`: nobody waited for the answer.

## Whitelist — `/servers/{id}/whitelist`

Who may join a server while its whitelist is on. For its owner and the people of its panel with the right
`whitelist`; it works while the server is down too. The server decides at its door ([Whitelist link](#whitelist-link)).

| Method | Path | |
| --- | --- | --- |
| GET | `/servers/{id}/whitelist?q=&offset=` | `{enabled, message, locked, taken, known, total, players: [{id, username, nickname, avatar_url, note, ends_at, added_by, by_console, added_at}]}`: 50 players by name, those whose name or note has `q`. `locked`: server.toml keeps the portal from changing it. `taken`: the server has this very list; `known`: it took one before |
| PUT | `/servers/{id}/whitelist` | `{enabled?, message?}` → 204. `message`: what a refused player reads, at most 256 bytes; empty for the general words |
| POST | `/servers/{id}/whitelist/players` | `{names, note?, ends_at?}` → `{added, already, unknown}`: 1 to 500 usernames or account ids; who is on it stays as they are. At most 5000 on a list (`409 whitelist_full`) |
| PUT / DELETE | `/servers/{id}/whitelist/players/{user}` | `{note, ends_at}` → 204 / remove, with `?kick=true` from the game too → `{kicked}` |

A change is in the panel's log, and the server is told of it before the answer. `403 whitelist_locked`, `400
invalid_end` (it has passed).

## Public — `/public` (no sign-in)

`GET /public/servers?q=&tag=&offset=&limit=` → `{total, servers: [...]}` (online, reachable
(by the probe, or by punching through the server's router: `punch: true`) and listed, busiest
first; cached 5 s, by the website's CDN up to 30 s) · `GET /public/servers/{id}` · `GET /public/stats` → `{servers, players}` ·
`GET /public/avatars/{user id}/{tag}` → the profile picture (PNG; 404 once replaced or removed) ·
`GET /public/address` → `{address}`, the caller's own as the API sees it.

Each listing has `icon_url` (or null), the only picture the list carries, `region`: the
server's country as its ISO 3166-1 two-letter code (upper-case, `XK` for Kosovo), or empty, and
`key`: the server key (64 lowercase hex) clients connect with, pinned, or null for servers older
than session protocol 17 ([Server keys](#server-keys)), and `relayed`: true when the server is
reached through its owner's relay, whose address and port it lists
([Behind a relay](#behind-a-relay)), and `whitelisted`: true while the server has a whitelist on that its
build knows of.

`GET /public/servers/{id}/page` → a listed server's page, online or not (online here, as in the
list and on profiles, means players can reach it): `{id, name, owner,
description, tags, region, details: [{label, value}], upvotes, online, address, port, players,
max_players, version, key, punch, whitelisted, online_since, peak_24h, icon_url, banner_url}` (cached 5 s; `address`
to `online_since` are null while it is not online). `GET
/public/servers/{id}/pictures/{icon|banner}/{tag}` → the picture (icon, the server's logo: PNG
192×192; banner: JPEG 1500×300), cached for a year, `nosniff` and a sandboxing CSP; 404 once replaced or unlisted.
All text is plain: clients must render it as text, never as HTML.

## Friends — `/friends`

| Method | Path | |
| --- | --- | --- |
| GET | `/friends` | `{friends: [{id, username, nickname, avatar_url, online, playing, server: {id, name, icon_url} \| null}], incoming, outgoing, blocked}`; `server` is null on an unlisted server |
| POST | `/friends/requests` | `{username}` → `{status: "requested" \| "friends"}` (friends when they had asked you); `unknown_player`, `already_friends`, `blocked` (you blocked them), `cannot_add` (they blocked you), `too_many_friends` (500 with requests) |
| POST | `/friends/{user}/accept` | accept their request |
| DELETE | `/friends/{user}` | unfriend, decline or withdraw |
| PUT / DELETE | `/friends/{user}/block` | block (ends the friendship, stops requests both ways) / unblock |

A request to someone whose `friend_requests` is `nobody` is refused with `not_accepting`, unless
they had asked you. The launcher reaches the same routes under `/launcher/friends` with its token.
`online`: playing, or read this list in the last three minutes (the portal and the launcher read
it every 30 s while open; reading it marks you seen, at most once a minute).

## Profiles — `/users`

`GET /users/{id or username}` (sign-in optional) → `{id, username, nickname, avatar_url, joined,
staff, about, servers, assets, relation}`. Each of `about`, `servers` (listed servers: `{id, name,
description, region, online, players, max_players, icon_url}`) and `assets` (`{id, name,
description, updated_at}`, names only) is null when hidden from you: its owner's setting
(`show_about`, `show_servers`, `show_assets`: `everyone`, `friends` or `nobody`) says who sees it.
Someone the owner blocked sees all three hidden. `relation` (null signed out): `{me, friend: none |
friends | outgoing | incoming, blocked (you blocked them), can_request, can_message}`.
Privacy defaults: about and servers to everyone, assets to friends, friend requests from everyone
(`everyone` | `nobody`), messages from friends (`friends` | `nobody`). The launcher reads the same
under `GET /launcher/users/{id or username}` with its token.

## Messages — `/chat`

Stream Chat (getstream.io) carries messages and live updates; the portal decides everything. The
API makes every conversation, member change and message server-side after its own checks; a
browser's token lets it only read the conversations it is in (the `romevi` channel type grants
members `read-channel` and `read-channel-members`, nothing else to anyone). Without
`PORTAL_STREAM_API_KEY` and `PORTAL_STREAM_API_SECRET` these routes answer `503`.

| Method | Path | |
| --- | --- | --- |
| GET | `/chat/token` | `{api_key, user_id, token, expires, channel_type}`: an hour's Stream token for you alone |
| POST | `/chat/direct` | `{user}` → `{id}`: the conversation with a friend, made if new (one per pair); `not_friends`, `cannot_message` (a block either way, or they take no messages) |
| POST | `/chat/groups` | `{name, members}` → `201 {id}`; members must be friends who take messages (`cannot_add`); at most 25 people, 20 groups owned |
| PATCH / DELETE | `/chat/groups/{id}` | rename `{name}` (owner) / delete it for everyone (owner) |
| POST | `/chat/groups/{id}/members` | `{members}` (owner): add friends |
| DELETE | `/chat/groups/{id}/members/{user}` | the owner removes someone, or anyone leaves (their own id); an owner who leaves hands the group to whoever joined first; the last one out deletes it |
| GET | `/chat/conversations/{id}` | `{id, kind, name, owner_id, members, can_send, reason}` (members only; 404 otherwise) |
| POST | `/chat/conversations/{id}/messages` | `{text}` (1 to 2000 characters) → `201 {id}`; direct messages are checked every time (`not_friends`, `cannot_message`) |
| POST | `/chat/conversations/{id}/read` | marks it read for you |

The launcher has every route above but `GET /chat/conversations/{id}` under `/launcher/chat` with
its token (`401` otherwise, a browser session included): the same checks and the same answers. It
carries no Stream client (Stream's licence does not go with the launcher's): it reads through the
portal, which asks Stream server-side as the player, so both show Stream's own unread counts, and it
hears of what happens on an answer the portal keeps open. The reads are limited per player (each asks
Stream); an account in no conversation is answered without asking Stream. `/launcher/chat/token` stays
for launchers from before.

| Method | Path | |
| --- | --- | --- |
| GET | `/launcher/chat/conversations` | `{conversations: [{id, kind, name, owner_id, members: [{id, name, image}], last: {id, text, user, created_at} \| null, at, unread}], unread, events_url}`: the 30 most recent, newest first; `unread` adds them up; `events_url` is where to open the events (the API's own address, past the website's proxy) |
| GET | `/launcher/chat/conversations/{id}` | as `GET /chat/conversations/{id}`, with `messages` (the latest 50, oldest first; Stream's notes and deleted messages left out) and `unread`; `?before={message id}`: the 50 before that one |
| GET | `/launcher/chat/events?after=` | server-sent events, each `{after, events: [{type, channel_id?, message?}], missed}`; see below |

`/launcher/chat/events` stays open for ten minutes and says what concerns the player as it happens, in
Stream's names: `message.new` (`message` as in a conversation; left out when it is too long to send,
so read the conversation), `notification.added_to_channel`, `notification.removed_from_channel`,
`channel.updated`, `channel.deleted`, `member.added`, `member.removed`, `ticket_updated` (their own
ticket). The first comes at once, without events or with what came since `after`. Open it again with
the last `after` when it ends: at once if it ended by itself, else after a random wait that grows
(when the portal restarts, everyone comes back). `missed: true`: something may have happened that is
not told, so read the conversations again. One person has four open at most (`429`), an instance 5000
(`503`); a quiet one gets a comment line every 25 seconds.

Support tickets stay in the portal: when one is opened, answered or closed, its owner and the
support staff get a Stream event `ticket_updated` `{ticket}` (no content), and their pages fetch it
again. Deleting an account deletes its direct conversations and the groups it owns, and removes it
and its messages from Stream.

## Reports — `/reports`

`POST /reports {kind: "player" | "server", target, reason, details?}` → `202`. Player reasons:
`cheating`, `harassment`, `hate`, `scam`, `name_or_picture`, `other`; server reasons:
`inappropriate`, `scam`, `cheats`, `impersonation`, `other`. One open report per reporter and
target. Staff (support role): `GET /reports/staff?closed=` · `POST /reports/{id}/close`.

## Server mods — `/mods`

`GET /mods/blocked` (no sign-in, `text/plain`): the mods that no game server may use, a compact JWS
(EdDSA, `typ` `romevi-mod-blocklist+jws`) signed with the release key ([security](security.md#blocked-mods)) over
`{format: 1, serial, issued, mods: [{sha256, name, why}], pages: [{page, why}], creators: [{source,
creator, why}], sources_off: [{source, why}], sources_on, vicemods}`. `serial` goes up with every change;
`issued` is in seconds since 1970; `why` is a sentence for players. `mods` names a package or any file in
one, `pages` a mod in every version by its page's address, `creators` everything of one, `sources_off` a
source nothing new is downloaded from (`github`, `gitlab`, `codeberg`, `vipermods`, `vicemods`). `sources_on` holds `vicemods` while it is switched
on; `vicemods` (`{client_id, authorize_url, token_url}`) says how players sign in there, and is null while
each uses a token of their own. It has an `ETag` and may be cached
for a minute; `503` `unavailable` while the portal has no release key.

`POST /mods/reports {name, sha256?, page?, server?, reason, details?}` → `202`; reasons: `harmful`,
`rights`, `illegal`, `other`. The launcher sends it as `POST /launcher/mod-reports`. Staff (support role):
`GET /mods/reports/staff?closed=` · `POST /mods/reports/{id}/close` · `GET /mods/blocks` · `POST
/mods/blocks {kind: "file" | "page" | "creator" | "source", value, name, why, reason}` → `201 {id}` (`409`
`blocked`) · `POST /mods/blocks/{id}/lift {reason}`; `reason` stays with the staff. Admins: `GET` and
`PUT /mods/vicemods {on}` · `GET`, `PUT` (switches it on) and `DELETE /mods/sign-in` (switches it off), only
to addresses on vicemods6.com and its sign-in service. Every change is in
the audit log.

## Game servers — `/game`

All with `Authorization: License <key>`.

| Method | Path | |
| --- | --- | --- |
| POST | `/game/session` | `{instance_id, port, hostname, game_mode, version, players, max_players, key, relayed?, guard?, unlisted?, whitelist_locked?}` → `{server_id, lease_seconds, heartbeat_seconds, max_players, owner_id, relayed, whitelist}` (`whitelist`, `whitelist_locked`: see [Whitelist link](#whitelist-link); `owner_id`: the owning account, whom the server makes an admin; `key`: the server key, see [Server keys](#server-keys); `relayed`: see [Behind a relay](#behind-a-relay), false when left out; `guard`: `standard` or `strict` when the server asks for the anti-cheat, `none` when left out; `unlisted`: true when the server reports to another list or to none, so the public list leaves it out while its page, its joins and its licence work as ever; false when left out); `409 license_in_use` while another instance holds the key; `400 invalid_key` for a key that is not 64 hex digits, or none from a protocol 17 server |
| POST | `/game/heartbeat` | `{instance_id, players, max_players, accounts?, outside_port?, relay?}` every `heartbeat_seconds`, answered like the session; `accounts`: the portal account ids playing now; `outside_port`: see [Punching through a router](#punching-through-a-router) (left out, there is none); `relay`: see [Behind a relay](#behind-a-relay); `409 lease_lost` means start a new session |
| POST | `/game/release` | `{instance_id}` on shutdown |
| GET | `/game/assets` | header `X-ROMEVI-Instance`; the newest version of each assigned asset |
| GET | `/game/assets/{version_id}/package` | header `X-ROMEVI-Instance`; the package zip (or a redirect to a five-minute storage link) |
| POST | `/game/players` | username, nickname and picture of players who joined ([Players who joined](#game-server--gameplayers)) |
| POST | `/game/profiles` | a player's profile fields, as they decided ([Profile sharing](#profile-sharing)) |
| POST | `/game/profiles/poll` | the answers to profile prompts ([Profile sharing](#profile-sharing)) |
| GET | `/game/punches?wait=` | header `X-ROMEVI-Instance` → `{punches: [{id, address}]}` ([Punching through a router](#punching-through-a-router)) |
| POST | `/game/panel/link`, `/game/panel/answers`, `/game/panel/figures` | the panel's orders, their answers and the hourly sums ([Panel link](#panel-link)) |

A `page` that older servers send with their session is ignored: the owner sets the page in the
portal (see Servers).

`instance_id` is a random UUID the server process makes once at startup. The listed address is
the address the request came from (for a relayed server, its relay's: see
[Behind a relay](#behind-a-relay)); `port` is the game port players connect to. `version` is the
server's session protocol (`"17"`). `max_players` is the slot count the server reported, 1 to 2048 (none or 0: 2048).

### Server keys

A session protocol 17 server speaks QUIC on one UDP port and proves who it is with its own
Ed25519 key, made on its first start. Its **server key** is SHA-256 of its certificate's
SubjectPublicKeyInfo: 32 bytes, sent as 64 hex digits (either case; the portal answers in
lowercase). The server sends it as `key` with every `/game/session`; protocol 17 servers must,
older ones send none (`400 invalid_key` otherwise). The portal keeps it on the lease, and a new
session replaces it: a server that lost its key makes a new one, and players get the new one
from then on. A changed key (or address, port or protocol) makes the server unlisted until the
portal has reached it again.

So the portal vouches: "the holder of this license, at this address, uses this key". It hands
the key out with the public list, a server and its page (`key`), and with join tickets
(`POST /launcher/join` with `server`). Launchers and games connect with it pinned and refuse any
other key.

### Reachability

A live lease is listed only once the portal has reached the server there, at the lease's address
and `port`, the way players do:

QUIC on UDP, ALPN `romevi/1`, TLS 1.3 with the lease's server key pinned (the key, and the
handshake's signature made with it; certificate names and dates are not checked), then
`PUBLIC 1\n` on a stream. A server that shows another key is `identity mismatch`; no answer on
the UDP port within 5 seconds is `no answer on UDP`. A session without a server key is refused
(`invalid_key`): servers before protocol 17 cannot start one.

The server counts as reachable when the first line back starts with `SERVER 1 ` (the answer the
launcher reads before joining). Connect and answer each have 5 seconds; at most 4 KB are read.
The check runs right after
`/game/session` (a new server is listed within seconds) and then about once a minute while the
lease lives; the list keeps a server for three minutes after its last success. Every API
instance runs the checks: each claims the leases due with one atomic update (`probed_at`), so a
lease is checked by one instance at a time, with at most 32 checks in flight per instance.

Private, loopback, link-local, shared (CGNAT, `100.64.0.0/10`), multicast, unspecified,
documentation and other special-purpose addresses, IPv4 and IPv6, are never contacted: such a
server is never listed, and its owner sees `private address`.

### Behind a relay

A server its owner hosts behind a relay (a small program the owner runs on a machine with a
public address; it forwards players' UDP packets to the game server, which connects out to it)
starts its session with `relayed: true`. Then:

- The request's address is **not stored**. The lease waits, unlisted and unprobed (the owner
  sees `waiting for the relay`), until a heartbeat names the relay.
- Each heartbeat names the relay players connect to, `relay: "ip:port"` (IPv6 as `[ip]:port`).
  A public address becomes the lease's address and `port`; a new one unlists the server and is
  probed at once (at most once per probe interval, else at the next round), exactly as above:
  with the server's key pinned, which proves the relay really fronts this server. No `relay`,
  or one that is not a public address: the lease waits again, unlisted.
- `outside_port` is ignored, and `punch` is always false.
- The reply says `relayed: true`; a server that asked for a relay and does not see it is
  talking to a portal without relays, and stops.

On a lease that is not relayed, `relay` is ignored. The public list and a listed server
(`/public/servers`, `/public/servers/{id}`) give `relayed` (true for a relayed server), and the
owner's view of a server gives it too; players join it like any other, at the listed address.

### Panel link

The running server and the small process beside it (`part`: `server`, `keeper`) each keep one request open:

- `POST /game/panel/link` `{form: 1, part, instance_id, rights, statistics, state}` → `{orders: [{id, kind, args,
  by: {account, name, owner, rights}}]}`: at once when orders wait, else when one comes, or empty after 25 s.
  Each order is handed out once. `state` is at most 8 KB. A part that has not asked for 40 s is gone.
- `POST /game/panel/answers` `{id, ok: true, result}` or `{id, ok: false, error: {code, message}}` → 204; at most
  2 MB.
- `POST /game/panel/figures` `{run, hours: [{hour, seconds, player_seconds, players_max, joined, left_quit,
  left_crashed, left_launcher, left_lost, answers, answer_micros, script_millis, memory_max, crashes}]}` → 204:
  sums of an hour (`hour`: Unix seconds / 3600), 0 when left out. Sent again, they replace those of the same
  hour and `run`. Hours older than three days are left out.

`power.start` and `power.kill` go to the keeper; everything else to the server, or to the keeper while the
server is down. A new license key ends both links.

### Whitelist link

- Every answer to `/game/session` and `/game/heartbeat` has `whitelist`: `{enabled, revision}`, or null for a server
  that never had one. A server that has another revision takes the list anew.
- `POST /game/whitelist` (no body) → `{enabled, revision, message, staff: [account], players: [{account, name, until}]}`:
  the whole list; `until` in Unix seconds or null. `staff` (the panel's people) always get in, as the owner does.
- `POST /game/whitelist/change` `{action: "on" | "off"}`, `{action: "add", name, seconds?}` or `{action: "remove", name}`
  → the new list: a change from the server's own console. `400 no_such_account`, `400 not_on_it`.
- After a change on the portal the server gets the panel order `whitelist.look` `{kick: account | null}` and takes the list
  at once; it answers `{kicked}`.
- `whitelist_locked: true` with the session: the server's server.toml (`[portal_control]`) keeps the portal's pages from
  changing its whitelist. Its console still can.

### Punching through a router

For a server whose router forwards no port. `outside_port` (heartbeat) is the UDP port the
server's router gives its game socket outside: the server asks two STUN servers, one after the
other, every 20 seconds from that socket (which also keeps the router's way open), and names the
port only when both saw the same one, so the router keeps one port for every address and players
can punch through it. Each heartbeat says it again or leaves it out (none); a new session starts
without. It is taken only from a heartbeat that comes from a public address. A server with one is listed and online on its public page even when the probe does not
reach it: then the list and the page give `port` as that port and `punch: true`, and the
launcher punches before it connects (see
[Joining through a router](#joining-through-a-router)).

`GET /game/punches?wait=15` (header `X-ROMEVI-Instance`) answers with the punches waiting for the
server, each once: `{punches: [{id, address: "ip:port"}]}` (IPv6 as `[ip]:port`, at most 32 per
answer). With none waiting it holds the request up to `wait` seconds (at most 25): a punch made
on any API instance answers it at once (only while an instance's notification connection to the
database is down, within about 2 seconds). For
each address the server sends a few small UDP datagrams from its game port (they start with a
byte QUIC never uses, and the player's game drops them), so its router lets the player's
connection in.

 (only its own files, a `manifest.toml` or
`manifest.lua` at the top); check it against the `sha256` from `/game/assets` before loading it.

## Assets — `/assets`

Hosted assets are for ROME VI developers for now: every `/assets` route answers anyone without
the developer role (admins hold every role), signed in or not, `404 not_found` as an unknown
route does, and `/game/assets` serves only assets whose owner has the role.

`GET /assets` · `POST /assets {name, description?}` · `GET/PATCH/DELETE /assets/{id}` ·
`POST /assets/{id}/versions` (multipart: `file`, a zip with `manifest.toml`, which must
be valid TOML of at most 1 MiB, or `manifest.lua`, the only one servers up to build 14 read; `400 invalid_package` says
what is wrong; a file that ends in `.pluto` is refused; optional `version`, the
owner's name for it such as `1.2.0`, unique per asset; optional `notes`, what changed) ·
`PATCH /assets/{id}/versions/{version_id} {notes?, withdrawn?}` ·
`PUT /assets/{id}/servers {server_ids}`.

Each upload is a new numbered version (`version`, plus `label` and `notes` when given); the last
10 are kept. An upload is at most 64 MiB (`413 too_large`). Servers get the newest version that
is not withdrawn: withdrawing a bad release sends them back to the one before on their next start,
and `withdrawn: false` restores it.

## OAuth 2.0 — `/oauth`

The portal is an OAuth 2.0 authorization server; other ROME VI programs sign in to an account
through it. Metadata (RFC 8414): `GET /.well-known/oauth-authorization-server` (also
`/api/v1/oauth/metadata`).

| Client | `client_id` | Redirect URI | Scopes |
| --- | --- | --- | --- |
| ROME VI launcher | `romevi-launcher` | `http://127.0.0.1:<port>/callback` or `http://[::1]:<port>/callback`, any port from 1024 | `launcher` |

Clients are public (no secret), so PKCE with S256 is required (RFC 7636, RFC 8252):

1. The client makes a random `code_verifier` (43–128 characters), listens on its loopback
   address and opens the website's
   `/oauth/authorize?response_type=code&client_id=…&redirect_uri=…&code_challenge=<base64url(SHA-256(verifier))>&code_challenge_method=S256&state=<16+ random characters>&scope=launcher`.
2. The page checks the request with `GET /oauth/authorize?<the same query>` →
   `{status: "ask", client_id, client_name, scope}`, `{status: "refused", error, message}` (an
   unknown client or redirect URI: shown, never redirected to) or `{status: "redirect", redirect}`
   (any other mistake: sent back to the client as `error`, `error_description`, `state`).
   The person signs in and answers; the page calls `POST /oauth/authorize {…the query, approve}`
   with the browser session and sends the browser to the returned `redirect`: the client's
   address with `code`, `state` and `iss`, or `error=access_denied`.
3. The client checks `state` and `iss` (the portal's address), then calls `POST /oauth/token`,
   form-encoded: `grant_type=authorization_code&client_id&code&redirect_uri&code_verifier`, and
   optionally `device` (shown in the account's list) → `{access_token, token_type: "Bearer",
   expires_in: 3600, refresh_token, scope}`. A code is good for five minutes and once.
4. Before the hour is up (or on a `401`), `POST /oauth/token`
   `grant_type=refresh_token&client_id&refresh_token` → the same shape, with a **new** refresh
   token: keep it and drop the old one. A refresh token used twice ends the sign-in.
5. Signing out: `POST /oauth/revoke` `token=<either token>&client_id` → 200 (RFC 7009). It ends
   the whole sign-in.

Token errors follow RFC 6749: `{error, error_description}` with `invalid_request`,
`invalid_client` (401), `invalid_grant`, `unsupported_grant_type`, `slow_down` (429). A sign-in
lapses after 90 days without a refresh. Changing or resetting the password, signing out
everywhere else, and an admin disabling the account end every one; an account keeps at most 20
per client.

## Launcher — `/launcher`

`GET /launcher/me` (launcher) → `{id, username, nickname, roles, trusted, avatar_url}` (a path on the portal) ·
`GET /launcher/signins` · `DELETE /launcher/signins/{id}` (browser session): the first paths of
`GET /account/launchers` and `DELETE /account/launchers/{id}`, kept as aliases. New code uses
`/account/launchers`.

### Problem reports

`POST /launcher/reports {subject, body}` (launcher) → `201 {id, number, url}`: a `bug` support
ticket in the player's name, with the report they read in the launcher (its log, names and
folders removed there). `url` is the ticket's page on the portal, where staff answer. The same
limits as `POST /support/tickets` apply.

The launcher has the player's own tickets with its token: `GET` and `POST
/launcher/support/tickets`, `GET /launcher/support/tickets/{id}`, `POST …/{id}/messages` and `POST
…/{id}/close` answer as the same paths under `/support`. A staff role counts for nothing here: other
people's tickets are `404`. A ticket whose `status` is `answered` waits for the player.

`POST /launcher/player-reports` (launcher) is `POST /reports`: a player or a server reported to
staff.

### Joining a game server

`POST /launcher/join {audience, server?, connection_key?, guard_session?}` (launcher) → `{ticket, expires_in: 60, key,
guard, project_test, guard_pass_until?}`.
`audience` is the game server's sign-in key (64 hex), which the server publishes in its `PUBLIC 1`
answer. `server` (optional) is the server's portal id when the player chose a listed server: the
player's play session there starts, so that server may ask for their profile ([Profile
sharing](#profile-sharing)). An id no server has is ignored; older launchers leave it out. With
`server`, `key` is that server's key ([Server keys](#server-keys)), read from its live lease at
that moment, listed or not; it is null without `server`, while the server is not running, and for
servers older than protocol 17. The launcher and the game connect with it pinned. The launcher
sends the ticket to that server, encrypted to the same key (the server's `AUTH` request); the
server checks it and signs the player in. Game servers never receive an access token.

`connection_key` (optional) is the server key (64 hex) the server proved on the launcher's
connection; anything else is refused (`400 connection_key`). When the portal has no key of its own
for the server, the ticket carries this one, so a server that passes the ticket on to another gets
nowhere with it. The portal does not vouch for it: `key` in the answer stays null.

The ticket is a compact JWS (RFC 7515), `alg` `EdDSA` (Ed25519, RFC 8037), `typ`
`romevi-join+jwt`, `kid` naming the key. Claims: `iss` (the portal's address, as in the OAuth
metadata), `aud`, `sub` (account id), `iat`, `exp` (one minute later), `jti`, and `key` when there
is one (the server key as in the answer, else the `connection_key` given). It says nothing else
about the player: a server asks the portal who the account is
([Players who joined](#game-server--gameplayers)). A server takes a ticket only if the signature
checks against
`GET /oauth/jwks` (RFC 7517, `OKP`/`Ed25519` keys, also the metadata's `jwks_uri`), `iss` and
`aud` are its own, it has not run out, its `jti` is new, and `key`, when present, is its own
server key. The signing key is made on the
first start and kept in the database (`signing_keys`); nothing needs configuring.

With the [anti-cheat service](#anti-cheat) the ticket also says `guard` (`attested`,
`attested-virtual` or `unattested`), and with a guard session (`guard_session`) `platform`
(`windows` or `linux`) and `gsid` (the session's id). A ticket without `guard` comes from a portal
without the service; the answer's `guard` is then `none`. A banned player gets no ticket: `403
banned` (every server) or `403 banned_here`, with `error.notice` (`number`, `since`, `until`,
`category`, `reason`, `hardware`: the PC is banned, not the account; `appeal_url`: the portal's `/bans`
page with the case number, for a ban from every server only). While the service
is down, joins to servers that ask for the anti-cheat are `503 guard_unavailable`.

### Project test servers

A server for ROME VI's own tests, where developers join with builds of their own. `POST /servers`
with `project_test: true` makes one; it needs the developer role and can never be changed (`400
project_test_fixed`), so a public server never becomes one and the other way round. It is never
listed, has no public page and gets no punches.

`POST /launcher/join` with its `server` id gives a ticket only to accounts with the developer role,
and only while its owner has it too (`403 developers_only`); the server must be running with a server
key no other running server shows (`409 server_not_running`). Bans hold here as anywhere. The ticket says
`project_test: true` and `server` (the portal id), claims no other ticket carries. A game server takes
`project_test` only when `server` is its own id. Every such ticket is recorded.

### Joining through a router

A listed server with `punch: true` is behind a router that forwards no port
([Punching through a router](#punching-through-a-router)); `port` is its port outside.

`POST /launcher/punches {server_id, address}` (launcher) → `202 {punch_id}`. `address` is
`ip:port`, where the player's game socket is seen outside, as a STUN server told it from that very
socket. It must be public, with a port, and when it is the same family (IPv4 or IPv6) as the
request, its IP must be the request's (`400 invalid_address`). The server must be in the public
list now (`403 not_listed`). Limited per player; at most 64 punches wait for one server
(`429 rate_limited`). A punch lives a minute.

Then the launcher (and the game, from its own socket) connects; QUIC repeats its first packets
until the server's knock has opened the server's router, a second or so.

## Profile sharing

Every server a player joins gets their username, nickname and picture
([Players who joined](#game-server--gameplayers)). The rest a server's script asks for
(`GetPlayerProfile(src, fields, cb)`), and the player decides what each server gets. The values
always come from the portal, never from the player's PC, and they are never logged.

**Fields** the player decides about, always in this order: `email` (only while it is confirmed),
`about` (`""` when empty).

**Decisions**, per player, server and field: `shared` (the server gets it), `refused` (it does
not; the server may ask again, once per play session), `never` ("Don't ask again for this
server": it does not, and the player is not asked again until they allow it on the portal). A
field with no decision is undecided. Only `shared` fields are ever sent.

**On the server.** A server may ask only about a player on it now: the player's newest play
session (started by `POST /launcher/join` with `server`) is on this server, and either it
started under three minutes ago or one of this server's heartbeats listed the player (`accounts`)
in the last two minutes. Otherwise `403 not_on_server`. Joining another server ends being on
this one.

**Prompts.** When a server asks for a field that is undecided, or `refused` and not yet asked in
this play session, the portal opens a prompt (a *request*) for those fields: each field is put to
the player at most once per play session, whatever the outcome, never when it is `never`, and
`email` only while confirmed. The server hands the request's `id` to the player's game and
launcher (over its own connection to them); both show the prompt, with one checkbox per field, a
warning on email and "Don't ask again for this server", and the first answer settles it. A
request not answered within two minutes (`expires_in: 120`) expires: its undecided fields count
as refused for that request and stay undecided, so another play session may ask again. A
launcher that closes the prompt without an answer *dismisses* it: the request ends at once,
nothing is stored.

### Game server — `/game/players`

`POST /game/players`, with `Authorization: License <key>` and the live lease's `instance_id` (`409
lease_lost` otherwise): who the accounts are that joined.

```json
{ "instance_id": "uuid", "accounts": ["a player's portal account id (the ticket's sub)"] }
```

1 to 64 accounts (`400 invalid_accounts` otherwise). Answer:

```json
{ "players": [ { "account": "uuid", "username": "ron", "nickname": "Ron",
                 "picture": "https://.../api/v1/public/avatars/..." } ] }
```

One entry, in no set order, for each account that is on this server now (as under "On the server"
above); the others are left out. `picture` is left out when the player has none. Its own rate limit
per license: bursts of 120, then 20 a second, so a server of 2048 can ask about everybody at once.

A server without a license reads the same three from the public profile, `GET /users/{account id}`
([Profiles](#profiles--users)), where the picture is `avatar_url`, a path on the portal.

### Game server — `/game/profiles`

With `Authorization: License <key>` and the live lease's `instance_id` (`409 lease_lost`
otherwise). These two have their own rate limit per license (bursts of 120, then 20 a second;
`429 rate_limited`), not the rest of `/game`'s.

`POST /game/profiles`

```json
{ "instance_id": "uuid", "account": "the player's portal account id (the ticket's sub)",
  "fields": ["email", "about"], "prompt": true }
```

`fields`: 1 to 16 entries from the two above; repeats are ignored (`400 invalid_field`
otherwise). `account` must be a UUID (`400 invalid_account`). `prompt` (default `true`): `false`
when the player's launcher cannot show a prompt; then only the stored decisions answer and
nothing is put to the player (nor counted as asked). Answer:

```json
{ "profile": { "about": "I drive slowly." },
  "refused": ["email"],
  "request": { "id": "uuid", "fields": ["email"], "expires_in": 120 } }
```

`profile`: the fields shared now, with their values. `refused`: the other fields asked for (not
shared, undecided, or an unconfirmed email). `request`: null, or the prompt now open for
`request.fields` (a subset of `refused`); read its answer with the poll. A field is in exactly one
of `profile` and `refused`; both follow the order above.

`POST /game/profiles/poll`

```json
{ "instance_id": "uuid", "ids": ["request id", "..."] }
```

At most 64 ids (`400 too_many`). Answer: `{"requests": [...]}`, one entry for each id that is
one of this server's requests (others are left out, in no set order):

```json
{ "id": "uuid", "status": "pending" }
{ "id": "uuid", "status": "done", "profile": { "about": "I drive slowly." }, "refused": ["email"] }
```

`done` once the player answered or dismissed it, or it expired: `profile` and `refused` are the
player's decisions now for **all** the fields of the original `POST /game/profiles`, as there.
Poll every second or two while any is pending; a request is kept a day after it expires.

### Launcher — `/launcher/profile-requests/{id}`

With the launcher's token (`401` otherwise). Each player has a rate limit for these two together
(bursts of 20, then two a second).

`GET /launcher/profile-requests/{id}` → the prompt to show:

```json
{ "id": "uuid",
  "server": { "id": "uuid", "name": "the server's name as the portal lists it" },
  "fields": ["email", "about"],
  "email_verified": true,
  "expires_in": 97 }
```

`fields`: the fields to ask about, in display order. `email_verified`: whether the player's
email is confirmed (an unconfirmed one is never shared). `expires_in`: seconds left. Show the
portal's `server.name`, never a name the game server sent. `404 not_found` when the request is
not this player's or does not exist; `409 settled` when it was answered, dismissed or expired.

`POST /launcher/profile-requests/{id}` → `204`:

```json
{ "share": ["about"], "never_ask": false, "dismiss": false }
```

All optional. `share`: the fields the player ticked; every other field of the prompt is
`refused` (an email that is not confirmed counts as not ticked). `never_ask` ("Don't ask
again for this server"): the prompt's fields not ticked become `never`, and so does every field
the server was not asking about this time, except those already `shared`. `dismiss`: the prompt
was closed without an answer; nothing is stored and the request ends now (`share` and
`never_ask` are ignored). Errors: `400 invalid_field` (a name that is neither field), `404
not_found`, `409 settled` (the first answer counts; later ones, and answers after expiry, are
refused).

### Launcher — `/launcher/profile-shares`

What the launcher asks the player before they join a server: their email address and their about
text, each on its own. With the launcher's token (`401` otherwise), within the rate limit of the requests above.

`GET /launcher/profile-shares` → every server with a decision for one of the two:

```json
{ "email_verified": true,
  "servers": [ { "server_id": "uuid", "name": "the server's listed name",
                 "fields": { "email": "refused", "about": "shared" },
                 "updated_at": "2026-12-26T20:00:00Z" } ] }
```

`PUT /launcher/profile-shares/{server}` `{"field": "email" | "about", "decision": "shared" |
"refused"}` → `204`. It needs no earlier decision for the server. Errors: `400 invalid_field`, `400
invalid_decision`, `400 email_not_confirmed` (`shared` for an address that is not confirmed), `404
not_found` (no server has this id).

### Account — `/account/profile-shares`

With the browser session (the Profile page's "Servers you share with").

`GET /account/profile-shares` → every server the player has a decision for, by name:

```json
[ { "server_id": "uuid", "name": "the server's listed name",
    "fields": { "about": "shared", "email": "never" },
    "updated_at": "2026-12-13T20:00:00Z" } ]
```

A field left out of `fields` is undecided. `updated_at`: the latest decision's time.

`PUT /account/profile-shares/{server}` `{"field": "email" | "about", "decision": "shared" | "refused"}`
→ that server's entry, as above. Switching a field off stops future answers; what the server
already received cannot be taken back. Any field may be set, `never` ones included (that ends
their "Don't ask again"). `404 not_found` for a server with no decisions; `400 invalid_field`,
`400 invalid_decision` (`never` is set only from a prompt).

`POST /account/profile-shares/{server}/ask-again` → `204`: undoes "Don't ask again": its `never`
fields become undecided, so the server may ask about them again. A server left with no decisions
drops out of the list.

Deleting the account or the server deletes its decisions, play sessions and requests. Old play
sessions are deleted after two days (a player's newest stays); requests a day after they expire.

## Telemetry — `/telemetry`

Each player's game records their play for future anti-cheat work and sends it here directly,
never through the game server. [telemetry.md](telemetry.md) has the batch format and what the
launcher and the game do.

- `POST /launcher/telemetry {server}` (launcher) → `{token, expires_in: 3600, url}`: a token
  for the signed-in player on the server with that portal id, good only for sending
  telemetry (`unknown_server` when no server has the id). `url` is where batches go.
- `POST /telemetry/batches` with `Authorization: Bearer <telemetry token>`, `Content-Type:
  application/vnd.romevi.telemetry+zstd` and a batch as the body → `202 {accepted, duplicate}`.
  Refusals: `invalid_token` (401), `wrong_server` (403: the batch names another server than
  its token), `bad_content_type`, `bad_batch`, `unsupported_version`, `bad_time` (400),
  `too_large` (413: over 256 KiB sent or 4 MiB decompressed, or over 100 000 records),
  `rate_limited` (429: 8 at once, then one per 15 seconds per player).

Both answer `503 telemetry_disabled` when the portal stores no telemetry.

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

## Quotas, downloads, support, admin

- `GET /quotas` → `{limits: {servers, upload_bytes}, usage: {servers, assets, asset_bytes,
  online_servers}}`: the caps every account has (free, the same for everyone) and what this
  account uses
- `GET /downloads` (newest per product, channel and platform; `dev` only for the developer role) ·
  `GET /downloads/history?product=&channel=&platform=` · `GET /downloads/{id}` → `{url}`. Read with the
  browser session or the launcher's access token (`Authorization: Bearer romevi_at_…`), under the same
  rule; a launcher token that is not live is 401. A game server reads them with its license key
  (`Authorization: License <key>`) as the account that owns it, so a server whose owner has the
  developer role sees Dev; a key that is unknown or rotated is `401 license_invalid`, a disabled
  owner 403. `GET /downloads?channel=release|dev` lists that channel only: `403 developer_only` when
  the caller (or the key's owner) may not see it, `400 invalid_channel` for another name.
- `GET /downloads/{id}/manifest` → `{manifest}`: the release's signed manifest, under the same rule as
  its link (a release the caller may not see is 404). A compact JWS (`alg` EdDSA, `typ`
  `romevi-release-manifest+jws`) over `{format: 1, product, channel, platform, version, package:
  {name, size, sha256}, files}`. `files` is `[{path, sha256}]`, every file of the package with its
  path inside it; null when the package does not list its files. `manifest` is null for a release
  registered while the portal had no release key. `GET /downloads/keys` → the key that signs them, as a key set
  (RFC 7517), empty while there is none; a program that checks manifests should carry the key itself
  ([security](security.md#signed-releases)).
- `POST /releases` (release token) `{product: launcher|build|client|server|guard|mod, channel, platform?: windows|linux|any (default any), version, file_name, storage_key, size, sha256, notes?}`
  after uploading the file to `storage_key` · `POST /releases/uploads {product, channel, platform, version, file_name}` →
  `{storage_key, url}` (a PUT link to storage for an hour) · `PATCH /releases/{id} {notes}` · `DELETE /releases/{id}` ·
  `POST /releases/notes {note}`: a signed note for the anti-cheat service, unread by the portal.
  All with the release token; `scripts/publish-release.py` does the upload, registration and notes.
  A ZIP with a `SHA256SUMS` at its root (`sha256sum`'s own form) has its files listed in the release's
  manifest; one without it, or whose list does not read, is published all the same, but for `mod`.
- Product `mod` is ROME VI as a mod for other game runtimes: `romevi-mod-windows.zip`, platform
  `windows`, one version folder of ROME VI's home (romevi-server `docs/design/ROMEVI-MOD.md`). It is
  loaded into a game, so it is published signed or not at all: `400 unlisted_files` without a readable
  `SHA256SUMS`, 503 while the portal has no release key.
- `GET /downloads/mod` (no sign-in) → `{manifest, url}`: the newest `mod` on the Release channel, its
  signed manifest and a link to its package for ten minutes; 404 while there is none. `romevi.dll` in a
  game installs ROME VI from it and believes only the manifest. The link is on storage's host or a path of
  this API; the DLL loads from `api.romevi.net`, `*.romevi.net` and `*.r2.cloudflarestorage.com` alone, so
  storage may move only to one of these.
- `GET /downloads/romevi.dll` (no sign-in) → the file: `mods/romevi.dll` of that package, checked against its
  manifest. This address stays, for the Downloads page and for mod sites; 404 while there is none.
- `GET/POST /support/tickets` · `GET /support/tickets/{id}` · `POST /support/tickets/{id}/messages {body}` ·
  `POST /support/tickets/{id}/close` · `GET /support/staff/tickets?status=` (support role)
- `GET /admin/users?q=` · `PATCH /admin/users/{id} {roles?, disabled?, remove_avatar?}` (admin role)

## Anti-cheat

The anti-cheat is a service of its own (`PORTAL_GUARD_URL`, [deploy](deploy.md#the-anti-cheat-service)). The
portal checks who asks and passes requests on; without the service, or while it is down, these routes
answer `503 guard_unavailable`. How a player is judged is not published.

- **Launcher:** `POST /launcher/guard/session` and `POST /launcher/guard/reports` carry the guard's own
  messages, unread by the portal. A banned player gets `403 banned` instead of a session.
  `GET /launcher/guard/program` → `{version, file_name, size, sha256, url}`, or null while none is published:
  the anti-cheat's newest program for Windows. `url` works for ten minutes; a path (`/api/v1/...`) is read from
  the API with the same token. Only the launcher gets it: it is not among the downloads.
  `POST /launcher/join`
  answers `409 guard_checking` while the player's PC is still being checked: the launcher asks again in a moment.
  A PC may have a pass for a limited time: the ticket then says until when
  (`guard_pass`, Unix seconds, beside the `guard` level) and so does the answer (`guard_pass_until`).
- **Player:** `GET /account/standing` → `{bans, appeals}` · `POST /account/appeals {ban, body, new_facts?}`
  (`ban`: the case number in the notice) · `GET /account/appeals/{id}`. One appeal for each ban, and a second
  one on new facts (`appeal_open`, `appeal_needs_new_facts`, `appeal_none_left`).
- **Game server** (license key): `GET /game/guard/sessions` → `[{session, account, level, alias, state}]`
  (`state`: `live`, `quiet` or `ended`; `alias`: the PC's name on this server, different on every server) ·
  `POST /game/guard/flags {flags}` → 202 · `GET /game/guard/bans` · `POST /game/guard/bans {account?, alias?,
  hardware?, all_servers?, source, reason?, until?}` → `201 {id, number, hardware, matching}` (`hardware`:
  the PC the account plays on, too; `matching`: `report_only` while bans on a PC are only recorded) ·
  `DELETE /game/guard/bans/{id}`. A server's bans hold on that server (`all_servers`: on every server of its
  owner); it can neither place nor lift a ban from every server.
- **Staff**, under `/admin/guard`: `GET /status` (`{configured, connected, service}`) for reviewers and
  admins; `POST /names {accounts?, servers?}` → `{accounts: {id: username}, servers: {id: name}}` (at most 500
  ids each; a deleted one is left out) for both; `GET /test-joins` and `/reviewers`, `PUT /reviewers/{id} {reviewer}` for admins;
  `GET /accounts/{id}/standing` for support and reviewers. A reviewer (`user.guard_reviewer`) reads cases,
  closes them without a ban and turns appeals down; only an admin approves a ban from every server, or
  answers an appeal in a way that lifts one or frees a PC. A reviewer prepares such an answer
  (`POST /appeals/{id}/prepare`), an admin carries it out (`POST /appeals/{id}/confirm`).
  `GET /accounts/{id}/stored`, admins only: what the
  service stores about an account, to answer its owner (categories, counts, dates and how long each is kept, PC
  checks, passes, bans, appeals; `not_told` names what is never told, the same for everyone); each look is in the
  audit log (`guard.stored_read`). `GET /collecting` → `{pc_check, identifiers,
  privacy_text}` and `POST /collecting {pc_check, identifiers}` for admins only: the two switches for what the
  anti-cheat may read about a PC, both off by default. One goes on only while the live website's
  `/privacy.json` (`{version, covers}`) names it, else `409 privacy_page_first`; `privacy_text` is that version.
  Each change is in the audit log (`guard.collecting`). The rest is passed on to the service, which
  has its own description.

`GET /api/health` answers 204 while the database does.

## Game catalog — `/catalog` (no sign-in)

`GET /catalog/{kind}?q=&class=&character=&pictures=&page=&size=` → `{kind, total, page, pages,
size, items}`: one page of a catalog kind (`vehicles`, `weapons`, `weapon_specs`, `peds`,
`clothing`, `styles` (hair, make-up and tattoos), `objects`, the blip kinds `blip_icons`, `blip_styles`, `blip_modifiers`,
`blip_colors`, the marker kinds `marker_types`, `marker_colors`, and any kind the synced catalog
adds), searched over the whole kind. The docs site (https://docs.romevi.net) browses a kind from
its static page files and asks this only for a query or a filter, from the visitor's browser:
every answer, errors and 304 included, carries `Access-Control-Allow-Origin: *` and
`Cross-Origin-Resource-Policy: cross-origin`, so any site may read it (a plain `GET` with no
credentials and no custom headers, so no preflight).

The data is the catalog the docs site publishes: the API reads it from
`https://docs.romevi.net/content/version.json` at the start and every five minutes, so a new
catalog reaches this endpoint within about five minutes of the docs site deploying, with no API
deploy ([deploy.md](deploy.md#documentation-docsromevinet)). Until the first load succeeds
(the docs site down at the start), every kind answers 404.

| Parameter | Meaning |
| --- | --- |
| `q` | At most 64 characters, no minimum. Found in the name, the display name, the class and both hashes; `0x` and 8 or 16 hex digits looks a key up exactly. Ranked: an exact name or display name, then names that start with it, then those that hold it, then entries that hold every word, each by name. Without it, the kind's own order (pictured first, then those with a display name, then by name; clothing, styles, objects and the blip and marker kinds but `blip_icons` by name; entries known by their key only last) |
| `class`, `character` | An exact value of the entries' `class` or `character` |
| `pictures` | `1`: only entries with a picture |
| `page` | From 1 (default 1). Past the end: no items, with the real `pages` |
| `size` | 1 to 100; default 60, clothing, styles, objects, animations, weapon attachments and vehicle parts 100 |

`items` are rows in the site's list form: `{name, hash, joaat?, display_name?, class?,
character?, image?, swatch?}` (`name` is null for an entry known by its key only; `swatch` is a
colour's RGBA as 8 hex digits); objects are names only (their keys are hashes of the names). Clothing holds the named garments and costumes, and
the items of the game's clothing categories that the game holds no name for (how many of each:
the docs site's `content/SOURCE.json`, `catalog.kinds`, and the catalog's `counts`). Those have `name` null,
a `display_name` that is a label (`Unnamed <category> 0x…`, not the game's) and the category's
`class`; scripts use them by `hash`, and `q` finds them by it (`0x05A365A9`) or by the label
(`unnamed shoes`). Their `character` is the story protagonist whose wardrobe kit holds the item
(`Jason`, `Lucia`, `Both`), `Other peds` when only other peds' kits do, or `Unknown`. Rows carry
no wardrobe data: a ped's `wardrobe` and a garment's `peds` are in the full entries (MCP
`get_catalog`, and the site's entry pages, whose shards hold each ped's outfits with their
pieces). Answers are cached for an hour (`Cache-Control:
public, max-age=3600`) and carry an `ETag` of the docs' version, which changes when the docs
site publishes other docs; `If-None-Match` with it answers 304. 404 for an unknown kind, 400 `bad_parameter` for a parameter out of range.

The blip and marker kinds (how many of each, and how many named: the docs site's `content/SOURCE.json`,
`catalog.kinds`, and the catalog's `counts`): every `hash` is the 32-bit JOAAT of the name.
`blip_icons`, each with a picture of the game's own texture where it has one, are what
`SET_BLIP_SPRITE` takes; `blip_styles` what `BLIP_ADD_FOR_COORDS`, `BLIP_ADD_FOR_ENTITY`,
`BLIP_ADD_FOR_RADIUS`, `_BLIP_ADD_FOR_STYLE` and `_BLIP_SET_STYLE` take; `blip_modifiers` what
`BLIP_ADD_MODIFIER` and `BLIP_REMOVE_MODIFIER` take; `blip_colors` the game's colour table, each
with its `swatch`; `marker_types` the three marker shapes, and `marker_colors` the colours the
game's scripts give markers. A style's or modifier's full entry has `stats` (parent, icon,
colours, overlays) and `links`, which name those entries as `<kind>/<name or hash>`.
Limited by address (`limits.catalog`: a burst of 60, then 20 a second), on top of the general
limit.

## Docs MCP server — `/mcp` (no sign-in)

`https://api.romevi.net/mcp` is a [Model Context Protocol](https://modelcontextprotocol.io)
server over the documentation, so an AI assistant can look things up instead of guessing.
It is outside `/api/v1`, read-only, needs no sign-in and no CSRF header, and is
rate-limited by address (`limits.mcp`, on top of the general limit). It speaks Streamable HTTP
without sessions (`rmcp`, the official Rust SDK): every request is a `POST /mcp` of one JSON-RPC
message, answered with JSON, so any instance answers any request. It answers from the docs the
docs site publishes, which the API reads from `https://docs.romevi.net/content/version.json` at
the start and every five minutes: a docs change reaches it within about five minutes of the
docs site deploying, with no API deploy ([deploy.md](deploy.md#documentation-docsromevinet)).
The page addresses it gives are on the docs site, at its root (`https://docs.romevi.net/owners/install`);
a guide's old address (`https://portal.romevi.net/docs/...`, `https://docs.romevi.net/docs/...`)
still finds it.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `search_docs` | `query`, `audience?` (owners, developers, players), `kind?` (guide, function, hook, command, setting, manifest, class, native…), `limit?` | Ranked results: id (`page:<path>` or `ref:<kind>/<name>`), title, page address, snippet |
| `get_page` | `path` (`owners/install`; `index`) | The guide's Markdown with its front matter |
| `get_reference` | `id` (`ref:function/Player.Get`, or a bare name; an id that is gone finds the entry that took its place, from the docs' aliases) | A readable summary, then the entry as JSON |
| `list_reference` | `kind` | Every entry of the kind: id, summary, status |
| `search_natives` | `query`, `namespace?`, `documented_only?`, `limit?` | Name, hash, namespace, confidence, signature |
| `get_native` | `name_or_hash` | Signature, how a script calls it, examples, then JSON |
| `list_namespaces` | | Each namespace with its counts |
| `get_catalog` | `kind` (vehicles, weapons, weapon_specs, peds, clothing, styles, objects, blip_icons, blip_styles, blip_modifiers, blip_colors, marker_types, marker_colors), `query?` (any length; `0x…` looks a key up), `limit?` (a page's size, default 20, at most 100), `page?` | `total`, `page`, `pages` and the page's entries in full with both hashes and their page addresses (clothing and blips: the entries known by their key only too, `name` null; clothing: `peds`/`peds_count`, the peds whose wardrobe kits hold an item; peds: `wardrobe`, the counts of its kit's items and its outfits and each outfit's name or name hash) |

Resources: every guide, as `romevi://docs/<path>` (Markdown). Prompts: `port_resource`
(`resource`: a resource written for another platform, to port; the name the prompt had before
still answers, unlisted) and `write_resource` (`idea`).

```sh
claude mcp add --transport http romevi https://api.romevi.net/mcp
```

Other clients (Claude Desktop, Cursor, VS Code) are covered on the docs site's
[Use with AI](https://docs.romevi.net/ai) page. A raw call:

```sh
curl -s https://api.romevi.net/mcp -H 'content-type: application/json' \
  -H 'accept: application/json, text/event-stream' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_native","arguments":{"name_or_hash":"SET_ENTITY_HEALTH"}}}'
```
