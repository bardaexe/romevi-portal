# Deploying

The simplest setup is one Linux server (2 vCPU, 4 GB RAM is plenty to start) with Docker:
PostgreSQL, the API and Caddy from `deploy/docker-compose.yml`, files in an S3-compatible bucket.

1. Point the domain's DNS (A/AAAA) at the server. Open ports 80 and 443.
2. Create the bucket and an access key limited to it. Cloudflare R2: an API token with
   Workers R2 Storage Bucket Item Write on that bucket; its ID is `PORTAL_S3_ACCESS_KEY_ID` and
   the SHA-256 (hex) of the token is `PORTAL_S3_SECRET_ACCESS_KEY`.
3. `cp deploy/.env.example deploy/.env` and fill it in.
4. `docker compose -f deploy/docker-compose.yml --env-file deploy/.env up -d --build`
5. Sign up on the portal, then make yourself admin:
   `docker compose -f deploy/docker-compose.yml exec api portal-api grant-role <username> admin`

## Website on Vercel

The website (`web/`) can run on Vercel while the API runs on the server above or on Railway
(below):

- Vercel project: Root Directory `web`, framework Vite (build `npm run build`, output `dist`).
  `web/vercel.json` sends each page address to its HTML (so reloading any page works; an address it does not list answers 404),
  `/api/*` to the proxy Function `web/api/forward.ts`, and asset uploads and launcher
  downloads (too big for a Function) straight to `https://api.romevi.net`. Change that host
  in `web/vercel.json` if the API lives elsewhere. The requests a game server holds open
  (`/game/punches`, `/game/panel/link`) go straight there too: a Function is billed for its memory
  for as long as a request waits in it. The catalog search goes the same way. Vercel adds
  `PORTAL_PROXY_SECRET` to all of these itself (`routes`), and the API then takes the visitor's address
  from `X-Vercel-Forwarded-For`. After a change there, `https://portal.romevi.net/api/v1/public/address`
  must still answer your own address, also when the request brings an address header of its own.
- Vercel environment variables: `PORTAL_API_ORIGIN` (default `https://api.romevi.net`) and
  `PORTAL_PROXY_SECRET` (the same value as in `deploy/.env`).
- Vercel needs only those two variables: the API's secrets stay with the API.
- In the Vercel dashboard turn on Web Analytics and Speed Insights; BotID needs nothing more
  (Deep Analysis is a Firewall setting on paid plans). The page loads them only on a Vercel
  build. BotID guards sign-up, sign-in, password reset, resending the confirmation email and
  new support tickets (`web/src/lib/protected-routes.ts`); the proxy refuses those requests
  when they look automated.
- The API server: `PORTAL_DOMAIN=api.romevi.net` (DNS A/AAAA to it), `PORTAL_PUBLIC_URL`
  stays `https://portal.romevi.net`, and `PORTAL_PROXY_SECRET` set. The API believes the
  visitor address the proxy reports only with that secret.
- Vercel's CDN keeps what the API marks `immutable` (pictures and avatars, whose address
  changes with each upload) for a year, headers included. A push redeploys the website before
  Railway has the new API, so a change to those responses' headers can be cached from the old
  API. After such a change, once Railway is live, purge the cache from the repository root:
  `vercel cache purge --type cdn --yes`.
- Public answers live briefly on that CDN, as the API's `Cache-Control` says: the server list, a
  server's page and the network's numbers for 15 seconds, and 15 more while the next copy is
  fetched. An answer without a rule of its own says `no-store` (`platform::http::api_headers`),
  which no CDN keeps.

## Documentation (docs.romevi.net)

The documentation lives in its own repository, `romevi-docs`: the guides, the reference, the
game catalog with its pictures, the docs site's own pages (Use with AI), the scripts that sync
them from romevi-server and build the catalog, and the site itself, served at
https://docs.romevi.net (Vercel). Its pages are at the root (`/owners/install`,
`/natives/<name>`, `/catalog/vehicles/<name>`), and `https://portal.romevi.net/docs/*` redirects
(308) to the same path there without `/docs` (`/docs` itself to the docs' home).

The API still answers from that documentation, for the MCP server (`/mcp`) and the catalog search
(`GET /api/v1/catalog/{kind}`, which the docs site calls from the browser), but nothing of it is
in this repository or in the API's build. The docs site publishes it as one file for the API:
`/content/version.json` names `/content/api.<version>.json`, which holds the guides, the site's
own pages, the sidebar, the reference, the sync's record and the catalog. The API reads it at
the start (waiting up to 30 seconds for it, then serving without it and trying again every 30
seconds; the start never fails for it) and then asks for the version every five minutes,
fetching and swapping in the new file when it changes. So a docs change reaches the MCP server
and the catalog search within about five minutes of the docs site deploying, with no API
deploy. Each load is logged (`docs loaded`, with the version and the counts); a failure is a
warning and leaves the docs in use as they are.

- `PORTAL_DOCS_URL` (default `https://docs.romevi.net`): another docs site to read from.
- `PORTAL_DOCS_DIR`: read a romevi-docs checkout (its `content/` and `pages/`) from disk once
  instead, for development.

The API's tests read the docs that way too: they need romevi-docs checked out beside
romevi-portal (`../romevi-docs`), or `PORTAL_DOCS_DIR` pointing at a checkout.

## API on Railway

Instead of the server above, the API can run on [Railway](https://railway.com) with Railway's
PostgreSQL (the production setup: project `romevi-portal`, services `api` and `Postgres`):

- Railway builds `deploy/api.Dockerfile` (service variable
  `RAILWAY_DOCKERFILE_PATH=deploy/api.Dockerfile`, `PORT=8080`). `.railwayignore` uploads only
  what that build needs. Deploy from the repository root with `railway up --service api`, or
  connect the GitHub repository (`railway service source connect --repo owner/repo --branch
  main --service api`, after installing the Railway GitHub app) to deploy on every push.
- Service variables: the `deploy/.env` settings without `PORTAL_DOMAIN` and
  `POSTGRES_PASSWORD` (`PORTAL_DATABASE_URL` points at the managed database, below), plus
  `PORTAL_CLIENT_IP_HEADER=x-real-ip` (Railway's proxy reports the visitor there).
- Domain: `railway domain api.romevi.net --service api --port 8080` names a CNAME and a
  `_railway-verify.api` TXT record. In Cloudflare DNS both are DNS only (not proxied): the
  proxy would cap uploads at 100 MB.
- Railway ends an HTTP request after 15 minutes, which bounds the largest upload on a slow
  line.
- Railway's Hobby plan blocks outgoing SMTP, so mail goes through Cloudflare Email Sending's
  HTTPS API: set `PORTAL_CLOUDFLARE_ACCOUNT_ID` and `PORTAL_CLOUDFLARE_EMAIL_TOKEN`. Every send
  is logged (`email sent`, or `an email failed to send` with Cloudflare's reason).

### The release signing key

`PORTAL_RELEASE_SIGNING_KEY` signs the releases' manifests ([security](security.md#signed-releases)):
an Ed25519 private key, 64 hex digits. Optional: without it releases are published
unsigned, and everything else works. A value that is not 64 hex digits stops
the start. To set it up:

1. On your own PC, run `openssl rand -hex 32`. The line it prints is the private key: keep it in a
   password manager, and never in a repository, a chat or a CI secret.
2. In Railway, on the `api` service, add the variable `PORTAL_RELEASE_SIGNING_KEY` with that value and
   seal it (Railway then never shows it again). Deploy the change.
3. Open `https://api.romevi.net/api/v1/downloads/keys`. The `x` of the one key there is the public
   half; it is no secret.
4. Add that `x` to the launcher's list of release keys and to the one of `romevi.dll` (romevi-server
   `crates/romevi-mod`), and publish a launcher, then the mod. Product `mod` cannot be published before
   step 2 is live.

Releases published from step 2 on are signed. Earlier ones stay unsigned, and install as before.

To replace the key, add the new public half to the launcher and publish that launcher first, then
change the variable once players have updated. If the private key may have leaked, take the old public
half out of the launcher in that same release.

### The database on Railway

- The database is a Railway PostgreSQL service, `Postgres`, in the same project and in the
  API's region. Create it with `railway add --database postgres` from a folder linked to the
  project, or in the dashboard: + Create › Database › Add PostgreSQL. Then set its region (the
  service's Settings) to the one `api` runs in.
- On the `api` service, `PORTAL_DATABASE_URL=${{Postgres.DATABASE_URL}}`: a reference to the
  database service's own variable, so a changed password follows by itself. It is the private
  address, reachable only inside the project. Public Networking on `Postgres` stays off. Set
  it with single quotes so the shell keeps `${{…}}` as it is:
  `railway variable set 'PORTAL_DATABASE_URL=${{Postgres.DATABASE_URL}}' --service api`.
- The API applies the migrations when it starts. Each instance holds one `LISTEN` connection,
  so no transaction-mode connection pooler may stand between the API and the database.
- Admin commands run inside the service, where `PORTAL_DATABASE_URL` is set:
  `railway ssh --service api -- portal-api grant-role <username> admin` (and `revoke-role` the
  same way).
- A database shell: `railway connect Postgres`.
- **Moving an existing database in**: copy it **before** the API first starts against the new
  database (on start the API would create an empty schema there). Copy with
  `pg_dump --format=custom --no-owner --no-privileges` from the old database and
  `pg_restore --no-owner --no-privileges --single-transaction --exit-on-error` into the new,
  empty one, with tools of the new database's version (inside the `Postgres` service with
  `railway ssh --service Postgres`, the copy never leaves Railway). The new database's
  PostgreSQL must be the old one's version or newer. Then compare, on both sides, the row count
  of every table, the rows of `_sqlx_migrations` (the API refuses to start when an applied
  migration's checksum differs from its file) and the values of the sequences (so new tickets
  do not reuse a number). Only then point `PORTAL_DATABASE_URL` at the new database. Nothing
  may deploy the API between taking the copy and that switch: an API running against the old
  database would take writes the copy lacks.

## Player telemetry (Cloudflare R2)

The game sends each player's telemetry to the API ([telemetry.md](telemetry.md)), which keeps
it in a bucket of its own for 90 days. It is off until four variables are set; without them
`POST /api/v1/telemetry/batches` answers `503 telemetry_disabled` and the API runs as usual.

| Variable | Value |
| --- | --- |
| `TELEMETRY_S3_ENDPOINT` | The bucket's S3 API address without the bucket name: `https://<account-id>.r2.cloudflarestorage.com` (a bucket in the EU jurisdiction: `https://<account-id>.eu.r2.cloudflarestorage.com`) |
| `TELEMETRY_S3_BUCKET` | `romevi-telemetry` |
| `TELEMETRY_S3_ACCESS_KEY_ID` | The R2 API token's Access Key ID |
| `TELEMETRY_S3_SECRET_ACCESS_KEY` | The R2 API token's Secret Access Key |
| `PORTAL_API_URL` (optional) | `https://api.romevi.net`: where the game is told to send batches, straight to the API rather than through the website's proxy (a Vercel Function per batch). Default: `PORTAL_PUBLIC_URL` |

The owner's steps, in the Cloudflare dashboard (R2 Object Storage):

1. **Create the bucket**: Create bucket, name `romevi-telemetry`, location automatic (or a
   jurisdiction; the endpoint then names it, as above). Keep it private: no public access, no
   custom domain.
2. **Delete after 90 days**: the bucket › Settings › Object lifecycle rules › Add rule: name
   `delete after 90 days`, applies to all objects (or the prefix `telemetry/`), action
   *Delete uploaded objects* after **90 days**. This is the retention the privacy page states.
3. **An API token for this bucket only**: R2 Object Storage › Manage API tokens › Create
   Account API token (or User API token): permission **Object Read & Write**, *Apply to
   specific buckets only* › `romevi-telemetry`, no expiry (or a date you will renew before).
   Copy the Access Key ID and Secret Access Key once; Cloudflare shows the secret only now.
   The S3 endpoint is on the same page.
4. **Railway**: project `romevi-portal`, service `api` › Variables: set the four
   `TELEMETRY_S3_*` variables above and `PORTAL_API_URL=https://api.romevi.net`. Railway
   redeploys; the log says nothing about telemetry when it is on (`telemetry is off: …` when
   not), and `POST https://api.romevi.net/api/v1/telemetry/batches` without a token answers
   `401 invalid_token` instead of `503`.

The API holds batches in memory (at most about 64 MB) and writes them every three minutes, and
once more on shutdown: one Parquet file per player and server, at
`telemetry/v1/account=<account id>/date=<YYYY-MM-DD>/<server id>-<time>-<instance>.parquet`.
When the bucket cannot be reached the batches wait in memory for the next flush, and past the
cap the oldest are dropped (`telemetry buffer full` or `telemetry storage unreachable` in the
log). Deleting an account deletes its prefix. Read the files with DuckDB, for example
(credentials from an R2 token with Object Read):

```sql
CREATE SECRET r2 (TYPE r2, KEY_ID '…', SECRET '…', ACCOUNT_ID '…');
SELECT kind, count(*) FROM 'r2://romevi-telemetry/telemetry/v1/account=*/date=2026-12-*/*.parquet'
GROUP BY kind;
```

## Scaling out

The API keeps no state between requests beyond per-instance caches (the rate limits, the name
filters, the server list, the license keys looked up), so more instances can run behind a load
balancer against the same PostgreSQL. Instances hear of changes through PostgreSQL `NOTIFY` (new
names, changes to the server list, punches, rotated or deleted license keys) on one connection
each, and fall back to checking every few seconds (license keys: every minute) while that
connection is down. A connection pooler in front of PostgreSQL must be in session mode for that
connection: transaction pooling drops `LISTEN`. Each instance also checks that listed servers are reachable; they claim the servers
to check in the database, so adding instances spreads the checks instead of repeating them. The
checks are outgoing connections to game servers' ports: QUIC over UDP for protocol 17 servers
(one UDP socket per address family, from an ephemeral port), TCP for older ones. The API host
must be allowed to send UDP to any port and receive the answers. Point every instance at the
same database and bucket.
**The server panel needs one instance** for now: a game server's link and the browser's order meet in that
instance's memory (`features::panel`), so what is in an order never touches the database. With several
instances, send `/api/v1/game/panel/*` and `/api/v1/servers/*/panel*` to one of them; everything else can
spread. A restart of the API ends the links; the servers link again within seconds.

Migrations take a database lock, so instances can start together. PostgreSQL is the one shared
dependency: use a managed one with backups (and a connection pooler past a few hundred
connections) when you outgrow the compose setup.

## The anti-cheat service

Optional: without it the portal works as described here, with no anti-cheat. It is a program of its own on
the same private network, with its own database. On the API set `PORTAL_GUARD_URL` (its private address,
such as `http://guard-service.railway.internal:8080`) and `PORTAL_GUARD_CREDENTIAL` (a secret: on Railway
a reference to the service's own variable, so nobody copies it). A URL without a credential, or one that
is no URL, leaves it off with an error in the log. Removing `PORTAL_GUARD_URL` switches it off: joins ask
nobody any more, and bans kept by the service hold again only once it is back.
`GET /api/v1/admin/guard/status` says whether it is configured and answers.

## Backups

Back up PostgreSQL daily (`pg_dump`, or the provider's backups), and the bucket: it holds the
uploaded assets and the downloads. The telemetry bucket is not backed up: it keeps 90 days by
design, and a deleted account's telemetry must stay deleted.

On Railway: the `Postgres` service › Backups. Turn on the daily and the weekly schedule there;
a backup is restored from the same tab. Before any risky change (a large migration, a move),
also keep a `pg_dump --format=custom` file somewhere outside Railway. It holds personal data:
never in a repository, never uploaded anywhere public.
