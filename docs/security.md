# Security design

## Accounts and sessions

- Passwords: argon2id (19 MiB, 2 passes, 1 lane), hashed on a blocking thread. A sign-in for an
  account that does not exist still verifies against a dummy hash, so timing does not reveal
  which accounts exist. Sign-in errors never say which part was wrong.
- Sessions: 32 random bytes in an `HttpOnly; Secure; SameSite=Lax` `__Host-` cookie; only the
  SHA-256 is stored. Sign-out, a password change or reset, and an admin disabling an account end
  sessions at once. Fixed 30-day lifetime.
- The password again: changing the email or password, deleting the account, and the server panel's dangerous
  actions need it. For the panel, `POST /account/confirm` marks that one session as confirmed for 15 minutes
  (`sessions.confirmed_until`; use does not lengthen it). Sign-out, a new session and a changed password end it.
  Tries count against the account's sign-in limit. An account without a password is refused, never let through.
- Email and reset links: single use, hashed, 24 hours (confirm) or 1 hour (reset). The page drops
  the token from the address bar and sends no referrer.
- Username/email availability: per-instance bloom filters, so typing in the sign-up form rarely
  touches the database; a "maybe taken" is confirmed in the database, and the unique indexes stay
  the authority. Instances learn new names through `LISTEN/NOTIFY` and rebuild after reconnects.
- No third-party sign-in: accounts sign in to the portal with a password only.

## OAuth 2.0 (programs signing in)

The portal is its own OAuth 2.0 authorization server ([api](api.md#oauth-20--oauth)); the launcher
is its first client. Clients are registered in code and are public (no secret). PKCE (S256) is
required, codes go only to a loopback `redirect_uri` on the person's computer (RFC 8252), are
single use, hashed, five minutes, and bound to the client, the redirect URI and the challenge.
The authorization response carries `iss` (RFC 9207). Access tokens last an hour; refresh tokens
rotate on every use and a used one presented again ends the grant (RFC 9700). Tokens are stored
as SHA-256 only. An access token works only on its scope's endpoints (`launcher`), never on the
browser API, so it cannot change a password, an email or delete an account. A password change
or reset, signing out everywhere else, and an admin disabling the account end every grant.

Game servers sign players in with join tickets ([api](api.md#joining-a-game-server)): Ed25519
signed, one minute, naming one server's sign-in key (`aud`), single use on that server. A server
checks them offline against the published keys, so it never holds anything that works on the
portal, and a ticket a server receives cannot be used at another one. The signing key lives in
the database; anyone with database access could make tickets, as they could change accounts.

Telemetry tokens ([telemetry](telemetry.md)) are signed with the same key but have their own
`typ` (`romevi-telemetry+jwt`) and `aud`, so a game server never takes one as a join ticket nor
the portal a ticket as one. A token names one account and one server, lasts an hour, and
only sends that account's telemetry: it reads nothing and changes nothing else. Telemetry
comes from the player's own game, never from a game server, so a server cannot put words in
a player's record; what the game itself sends is the player's claim, kept as such.

Tickets for project test servers ([api](api.md#project-test-servers)) carry `project_test`, which lets a
game server take a game without checks. Only the portal can say it, from roles and a mark on the
license that no route changes. It can't be turned against another server: the ticket names the test
server's portal id and key, and none is given while another running server shows the same key.

## The anti-cheat service

A separate, closed program with its own database, reached only by the API over a private network with
a credential (`PORTAL_GUARD_CREDENTIAL`). The API holds none of its database credentials and no
identifier of any PC, so a flaw in the API can't give them away. The portal checks who is asking and
the staff role (the service checks the role again), passes only plain paths on, limits per player and
license, and records what staff change. It keeps a list of the accounts banned from every server, so
those bans hold while the service is down. Deleting an account is
passed on to the service, and repeated until it has answered.

## Signed releases

Every release has a manifest that says which build it is, its package's SHA-256 and the SHA-256 of
each file inside ([api](api.md#quotas-downloads-support-admin)). It is signed with an Ed25519 key
of its own, given to the API in `PORTAL_RELEASE_SIGNING_KEY` ([deploy](deploy.md#the-release-signing-key))
and never in the database, so someone with access to the database, or with the join tickets' key,
cannot sign a build. The launcher carries the public half in its own code and does not take it from the
portal: a changed file in storage, or a changed answer on the way, does not pass for a release.

What a signature says is that this portal lists this build with these files. The list is the
publisher's own (the package's `SHA256SUMS`), sent with the release token, so whoever holds that token
can publish a build that is then signed: the token is as sensitive as the key. A manifest is signed
once, when the release is registered, so a release changed in the database afterwards no longer matches
its own.

## Blocked mods

Staff can stop a server mod everywhere ([api](api.md#server-mods--mods)). The list is signed with the
release key, under a `typ` of its own, so neither the database nor a changed answer on the way can add or
hide an entry unnoticed, and launchers and servers need no further key. Its serial only goes up, and a
program needs a list signed within the last day: whoever holds the list back keeps programs from loading,
not a blocked one running.

## Cross-site requests

Every state-changing browser request needs `X-ROMEVI-CSRF: 1`, which a cross-site page cannot add
without a CORS preflight the API never grants; `Origin` and `Sec-Fetch-Site`, when present, must
be the portal. Cookies are `SameSite=Lax`. Game, release and launcher endpoints use header
credentials, not cookies, and are exempt; so are the OAuth token and revocation endpoints, which
take no cookie.

## Rate limits

Per address (an IPv6 address counts by its /64 network): every request, sign-in/up/reset,
availability checks. Per account: sign-in attempts
(slows distributed guessing). Per email address: emails sent. Per license: game API. Per user:
uploads, support messages, benchmark sessions, telemetry batches, punches and panel orders. Per address,
looser: OAuth approvals, token
exchanges and revocations. Limits are kept in memory per instance (GCRA).

## License keys

`romevi_sk_` + 32 random bytes, stored as SHA-256 with a short display prefix, shown once. One live
lease per server: the lease is a single conditional upsert (`ON CONFLICT … WHERE same instance OR
expired`), so two instances can never both hold it, whatever the number of API instances. Leases
expire 90 seconds after the last heartbeat. Rotating a key ends the lease. The listed address is
the request's source address, never one the server names, so the list cannot be aimed at a
third party.

A server behind its owner's relay (`relayed` in its session) is the one exception: the
request's address is not stored at all (not on the lease, not in the list), so the server's
home address stays out of the portal's data. The relay's address its heartbeats name is listed
only after the probe reached the server's own key there, so a made-up relay address stays
unlisted, and a private one is never contacted.

## Server keys

A session protocol 17 server has its own Ed25519 key and reports its fingerprint (SHA-256 of its
certificate's SubjectPublicKeyInfo) with `POST /game/session`, authenticated by its license key.
The portal stores it on the lease (`transport_key`) and vouches for it: the holder of this
license, at this address, uses this key. It hands the key to launchers with the server list and
the join answer, and puts it in the join ticket (`key` claim, which the server checks against its
own); launchers and games connect over QUIC with it pinned and refuse any other key, so nobody
on the path between a player and a server can read or change their traffic or pose as the
server. The trust root is the portal and its HTTPS: whoever steals a license key can report
another key, but could already run that server. A new key replaces the old one with the next
session, and the server is unlisted until the probe has reached it with the new key.

## Reachability probe

The portal lists a lease only after it reached the server there from the internet (`probe/`):
protocol 17 servers over QUIC on UDP with the lease's server key pinned (the probe's verifier
checks the key in constant time and the TLS 1.3 handshake signature; a server that shows another
key, or a copied certificate without its private key, is `identity mismatch` and not listed);
then `PUBLIC 1` and an answer starting `SERVER 1 `. The probe uses no
0-RTT, no session resumption and no SNI. That
connection goes only to the address the game server's own request came from, and never to a
private, loopback, link-local, CGNAT, multicast, unspecified, documentation or other
special-purpose address (IPv4 or IPv6, including IPv4 inside mapped, NAT64 and 6to4 IPv6
addresses), so a game server cannot use it to reach the portal's own network. It is bounded: 5
seconds to connect and 5 to answer, 4 KB read, 32 in flight per instance, each lease about once a
minute plus once per new session (sessions are rate-limited per license). `ROMEVI_KEYLOGFILE`
in the API's environment writes the probe's TLS secrets to that file (NSS key log format, for
Wireshark); it is off unless set, and logs a warning when on.

## The server panel

An order from a browser can do on a server whatever its owner could there, so it is checked twice and kept
nowhere:

- **Rights.** The owner has all; only the owner adds people and sets their rights. The API checks the right
  each order needs. The server checks it again, with the rights and accounts its own server.toml allows
  (`[portal_control]`, which no order can change). An account needs a confirmed email.
- **The password again.** Changing settings, secrets or templates, console commands, downloading, restoring or
  deleting a backup, and adding, changing or removing people need a session confirmed in the last 15 minutes.
  The API checks it, not only the page. Starting, stopping, restarting, kicking, banning and reading do not.
- **Nothing it carries is stored.** Orders and answers (settings, scripts, passwords being set, players, backups)
  pass through the API's memory for the seconds they take. They are not in the database, and not in its log. The
  panel's log keeps who, when, the kind, what it was about (a player's number, a resource, a file's path,
  the *name* of a console command, never its arguments) and the outcome. The line is written before the server
  is given the order; a download counts wherever it begins.
- **The link** is outgoing from the server, over https with its license key. A rotated or deleted key ends it at
  once. An answer reaches only an order given to that same server. At most 32 orders wait for one server.
  Those of a person whose rights change or end are dropped.
- **The whitelist** is the one thing of the panel that is stored here: accounts, end dates, who added whom, and the
  staff's notes. The server gets accounts, names and end dates, never a note. It goes with the server, an entry with its
  account, and 30 days after its end. An owner whose server.toml keeps the portal from changing it is obeyed here,
  also while the server is down.
- **Statistics** are sums of an hour for the whole server, without a player's name or account. The owner can
  turn them off on the server and delete them here.
- The log and the statistics are deleted after 400 days, and with the server.

What this cannot protect: someone who has the owner's portal password can give every order in their name;
someone with only a signed-in browser of theirs can still read, stop and restart the server, kick and ban.
Owners who do not want that turn `portal_control.enabled` off, or leave out `console`, `settings`,
`backups` and `setup`.

## Punches

The portal introduces a player and a server for hole punching, and is careful with addresses:

- A server learns a player's address only when that player's game asks to join it, and only the
  address the game is seen at outside. The player learns the server's public address and port,
  which they connect to anyway.
- Only servers in the public list get punches.
- The address a player asks to be knocked on must be public, and the request's own IP when it is
  the same family, so a player cannot have a server send datagrams to someone else. A server
  sends at most a few small datagrams per punch; punches are limited per player, at most 64 wait
  per server, and each lives a minute and is served once.
- The portal sends nothing over UDP for punches and never stores a player's address beyond the
  punch's minute (and its cleanup).
- A server is listed without the probe reaching it only while its heartbeats name the port its
  router shows outside, which the server checks with two STUN servers.

Uploads are untrusted: entry count, per-file and total sizes are capped while unpacking (declared
sizes are ignored), paths must stay inside the resource, links are refused, `.lua` files must be
UTF-8. The files are stored as uploaded; obfuscation is not part of the portal yet.

A game server downloads an asset only while it holds the live lease of a server the asset is
assigned to, over HTTPS, and checks the zip against the SHA-256 the portal lists. Storage is a
private bucket; a download is the API's answer or a signed link valid for five minutes.

Limits worth knowing: client scripts run on players' machines, so players can read them; a
server's operator can read its server scripts.

## Transport and headers

Caddy terminates TLS (HSTS), sets a strict Content Security Policy for the site (`script-src
'self'`, no framing), and overwrites `X-Real-IP`, the only client address the API trusts. The API
port is not published. API responses are `no-store`, `nosniff`, not framable.

## Secrets

All configuration comes from the environment. Secrets in memory are zeroized after use where the
types allow. `Authorization` and `Cookie` headers are marked sensitive and never logged.
