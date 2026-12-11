# Security design

## Accounts and sessions

- Passwords: argon2id (19 MiB, 2 passes, 1 lane), hashed on a blocking thread. A sign-in for an
  account that does not exist still verifies against a dummy hash, so timing does not reveal
  which accounts exist. Sign-in errors never say which part was wrong.
- Sessions: 32 random bytes in an `HttpOnly; Secure; SameSite=Lax` `__Host-` cookie; only the
  SHA-256 is stored. Sign-out, a password change or reset, and an admin disabling an account end
  sessions at once. Fixed 30-day lifetime.
- Email and reset links: single use, hashed, 24 hours (confirm) or 1 hour (reset). The page drops
  the token from the address bar and sends no referrer.
- Username/email availability: per-instance bloom filters, so typing in the sign-up form rarely
  touches the database; a "maybe taken" is confirmed in the database, and the unique indexes stay
  the authority. Instances learn new names through `LISTEN/NOTIFY` and rebuild after reconnects.
- Provider sign-in: `state` is random, stored hashed, single use, 10 minutes, and also bound to
  the browser by a cookie. Google uses PKCE. Steam answers are confirmed with Steam
  (`check_authentication`) and the `return_to` must match exactly. A provider account is never
  attached to an existing account by matching email: new provider sign-ins choose a username,
  and linking happens only from a signed-in account.

## Cross-site requests

Every state-changing browser request needs `X-ROMEVI-CSRF: 1`, which a cross-site page cannot add
without a CORS preflight the API never grants; `Origin` and `Sec-Fetch-Site`, when present, must
be the portal. Cookies are `SameSite=Lax`. Game and release endpoints use header credentials, not
cookies, and are exempt.

## Rate limits

Per address: every request, sign-in/up/reset, availability checks. Per account: sign-in attempts
(slows distributed guessing). Per email address: emails sent. Per license: game API. Per user:
uploads and support messages. Limits are kept in memory per instance (GCRA).

## License keys

`romevi_sk_` + 32 random bytes, stored as SHA-256 with a short display prefix, shown once. One live
lease per server: the lease is a single conditional upsert (`ON CONFLICT … WHERE same instance OR
expired`), so two instances can never both hold it, whatever the number of API instances. Leases
expire 90 seconds after the last heartbeat. Rotating a key ends the lease. The listed address is
the request's source address, never one the server names, so the list cannot be aimed at a
third party.

## Assets

Uploads are untrusted: entry count, per-file and total sizes are capped while unpacking (declared
sizes are ignored), paths must stay inside the resource, links are refused. Lua files are
obfuscated (locals renamed with exact Lua 5.4 scoping, strings encoded, layout removed); the
output is parsed again before it is kept.

Each version is encrypted with its own random key (XChaCha20-Poly1305, bound to the version id).
That key is stored sealed with `PORTAL_MASTER_KEY`. A game server gets it only while it holds the
lease of a server the asset is assigned to, sealed to an X25519 key it made for that request, so
neither storage, a proxy nor a log sees a usable key.

Limits worth knowing: scripts that run on players' machines can be obfuscated, not hidden; a
server operator's own machine necessarily sees decrypted server scripts while they run.

## Transport and headers

Caddy terminates TLS (HSTS), sets a strict Content Security Policy for the site (`script-src
'self'`, no framing), and overwrites `X-Real-IP`, the only client address the API trusts. The API
port is not published. API responses are `no-store`, `nosniff`, not framable.

## Secrets

All configuration comes from the environment. Secrets in memory are zeroized after use where the
types allow. `Authorization` and `Cookie` headers are marked sensitive and never logged.
