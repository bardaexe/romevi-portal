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
  `web/vercel.json` sends every page address to `index.html` (so reloading any page works),
  `/api/*` to the proxy Function `web/api/forward.ts`, and asset uploads and launcher
  downloads (too big for a Function) straight to `https://api.romevi.net`. Change that host
  in `web/vercel.json` if the API lives elsewhere.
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

## Documentation (`/docs`) and its data

The docs site (`https://portal.romevi.net/docs`) and the MCP server (`https://api.romevi.net/mcp`)
are built from content copied into this repository, so neither build needs romevi-server:

| Path | What it is |
| --- | --- |
| `web/content/site/**`, `web/content/nav.json` | romevi-server's `docs/site/` (the guides, `_nav.yml`) and the sidebar as JSON |
| `web/content/romevi-api.json` | romevi-server's `docs/api/romevi-api.json`: the reference, natives included |
| `web/content/catalog/` | The game catalog: `catalog.json` (a list per kind: vehicles, weapons, weapon specs, peds, clothing, the unnamed clothing items with a null name; blip icons, styles, modifiers and colours; marker types and colours; each in the order the site lists it; a ped's wardrobe as a summary: its counts and its outfits' names), `peds-details.jsonl` (each ped's wardrobe in full, one line a ped: its outfits and the pieces they hold; only the site's entry pages use it, the API does not embed it) and `objects.txt` (every object's name; keys are hashes of names) |
| `web/public/catalog/` | The catalog's pictures (WebP), served as `/catalog/...` |
| `web/content/SOURCE.json` | The romevi-server commit it came from, the catalog's counts, when it was copied |
| `web/docs-pages/` | The portal's own docs pages (Use with AI); not touched by the sync |

Copy a new version in with the sync script (needs Python with PyYAML and Pillow), then commit
`web/content` and `web/public/catalog`:

```sh
python scripts/sync-docs.py ../romevi-server                                   # guides and reference
python scripts/sync-docs.py ../romevi-server --catalog ../romevi-catalog/catalog.json   # and the catalog
```

The website's build (`web/docs-build/`, a Vite plugin) turns that into hashed JSON under
`/docs-data/` (one file per guide and per natives namespace, a compact natives index, the search
index), `/sitemap.xml` and `/robots.txt`, and the catalog into a folder per kind,
`/docs-data/catalog-<kind>.<hash>/` (one hash for the folder, so the bundle carries one address
per kind): `p/<n>.json` its pages (60 rows a page, 100 names for objects), `e/<xx>.json` its
entries in full by the first two hex digits of their name's JOAAT (`e/all.json` under 500
entries), and for objects `k/<xx>.json` and `j/<xx>.json` (model key and JOAAT → name). About
3,300 files in all, every one cached for a year. A ped's entry in its shard carries its whole
wardrobe from `peds-details.jsonl` (the build puts each `<kind>-details.jsonl` line in place of the
entry's summary), so a ped's page needs no other file. The site browses the page files and sends a
query or a filter to the API's `GET /api/v1/catalog/{kind}` ([api.md](api.md#game-catalog--catalog-no-sign-in)),
which searches the copy of `web/content` it embeds; both list a kind in the file's order.

The catalog itself (`../romevi-catalog/catalog.json`) is local and not in any repository; scripts
here add to it from the game's files and a memory dump of the running game, both local too:

```sh
# Clothing: the names the game holds, its item database, its outfits (see the script's help)
python -I scripts/catalog-clothing.py <names.tsv> ../romevi-catalog/catalog.json --items <items.tsv> --outfits <outfits.tsv>
# Each ped's wardrobe: read its kit file from packs.rpf (with the asset reader and its library
# index, for the labels of the models), then join the game's table of each model's outfits
node scripts/catalog-wardrobes-kits.mjs --game <game folder> --reader <asset reader app folder> --index <its library index folder> --out ped-kits.jsonl
python -I scripts/catalog-wardrobes.py ped-kits.jsonl <ped-outfits.tsv> ../romevi-catalog/catalog.json
```

Both print what they found and write `catalog.json` in place (keep a copy); then sync with
`--catalog`.

The blip and marker lists are built apart from the rest of the catalog and merged in:
`scripts/catalog-blips-markers.py build` reads the game's blip pictures and tables (exported
beside the catalog) and writes `staging/blips-markers.json` there;
`scripts/catalog-blips-markers.py merge <staging.json> <catalog.json>` puts its six lists, and
their `sources` and `counts`, into `catalog.json` and leaves every other list as it is. Their tests: `python -I -m unittest discover -s scripts -p "test_*.py"`.

A new catalog kind needs only its data: the sync script copies the lists in
its `CATALOG_LISTS` (add the kind there, and its pictures go to `web/public/catalog/<folder>/`),
the build and the API take every list in `catalog.json` as a kind, and the site pages it like
the others. `web/src/docs/catalog-kinds.ts` says how a kind is shown (title, cards or names,
which hash note and the natives that take its hash, the "Use it" example, pictures as glyphs or
colour swatches, the heading of the catalog's home page it is listed under, whether its entries
are in the docs-wide search); a kind it does not list gets the defaults. Entries with a `character` get a
second filter; `class` is the first. The API embeds `web/content` at
compile time (`crates/api/build.rs`), so Railway's build needs `web/content` too:
`.railwayignore` and `deploy/api.Dockerfile` include it. A push with new content redeploys both.

## API on Railway

Instead of the server above, the API can run on [Railway](https://railway.com) with a managed
PostgreSQL (the production setup: project `romevi-portal`, service `api`):

- Railway builds `deploy/api.Dockerfile` (service variable
  `RAILWAY_DOCKERFILE_PATH=deploy/api.Dockerfile`, `PORT=8080`). `.railwayignore` uploads only
  what that build needs. Deploy from the repository root with `railway up --service api`, or
  connect the GitHub repository (`railway service source connect --repo owner/repo --branch
  main --service api`, after installing the Railway GitHub app) to deploy on every push.
- Service variables: the `deploy/.env` settings without `PORTAL_DOMAIN` and
  `POSTGRES_PASSWORD` (`PORTAL_DATABASE_URL` points at the managed database), plus
  `PORTAL_CLIENT_IP_HEADER=x-real-ip` (Railway's proxy reports the visitor there).
- Domain: `railway domain api.romevi.net --service api --port 8080` names a CNAME and a
  `_railway-verify.api` TXT record. In Cloudflare DNS both are DNS only (not proxied): the
  proxy would cap uploads at 100 MB.
- Railway ends an HTTP request after 15 minutes, which bounds the largest upload on a slow
  line.
- Railway's Hobby plan blocks outgoing SMTP, so mail goes through Cloudflare Email Sending's
  HTTPS API: set `PORTAL_CLOUDFLARE_ACCOUNT_ID` and `PORTAL_CLOUDFLARE_EMAIL_TOKEN`. Every send
  is logged (`email sent`, or `an email failed to send` with Cloudflare's reason).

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

The API keeps no state between requests beyond per-instance caches (rate limits, name filters,
the 5-second server list), so more instances can run behind a load balancer against the same
PostgreSQL. Each instance also checks that listed servers are reachable; they claim the servers
to check in the database, so adding instances spreads the checks instead of repeating them. The
checks are outgoing connections to game servers' ports: QUIC over UDP for protocol 17 servers
(one UDP socket per address family, from an ephemeral port), TCP for older ones. The API host
must be allowed to send UDP to any port and receive the answers. Point every instance at the
same database and bucket.
Migrations take a database lock, so instances can start together. PostgreSQL is the one shared
dependency: use a managed one with backups (and a connection pooler past a few hundred
connections) when you outgrow the compose setup.

## Backups

Back up PostgreSQL daily (`pg_dump`, or the provider's backups), and the bucket: it holds the
uploaded assets and the downloads. The telemetry bucket is not backed up: it keeps 90 days by
design, and a deleted account's telemetry must stay deleted.
