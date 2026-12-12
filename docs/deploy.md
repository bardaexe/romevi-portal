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

## Scaling out

The API keeps no state between requests beyond per-instance caches (rate limits, name filters,
the 5-second server list), so more instances can run behind a load balancer against the same
PostgreSQL. Point every instance at the same database and bucket.
Migrations take a database lock, so instances can start together. PostgreSQL is the one shared
dependency: use a managed one with backups (and a connection pooler past a few hundred
connections) when you outgrow the compose setup.

## Backups

Back up PostgreSQL daily (`pg_dump`, or the provider's backups), and the bucket: it holds the
uploaded assets and the downloads.
