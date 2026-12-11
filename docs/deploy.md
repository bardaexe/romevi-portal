# Deploying

The simplest setup is one Linux server (2 vCPU, 4 GB RAM is plenty to start) with Docker:
PostgreSQL, the API and Caddy from `deploy/docker-compose.yml`, files in an S3-compatible bucket.

1. Point the domain's DNS (A/AAAA) at the server. Open ports 80 and 443.
2. Create the bucket and an access key limited to it (Cloudflare R2: R2 → Create bucket → Manage
   API tokens → Object Read & Write for that bucket).
3. `cp deploy/.env.example deploy/.env`, fill it in. Make the master key with
   `docker compose -f deploy/docker-compose.yml run --rm api portal-api gen-master-key` (or
   `openssl rand -hex 32`) and **back it up**.
4. `docker compose -f deploy/docker-compose.yml --env-file deploy/.env up -d --build`
5. Sign up on the portal, then make yourself admin:
   `docker compose -f deploy/docker-compose.yml exec api portal-api grant-role <username> admin`

## Scaling out

The API keeps no state between requests beyond per-instance caches (rate limits, name filters,
the 5-second server list), so more instances can run behind a load balancer against the same
PostgreSQL. Point every instance at the same database and bucket, with the same master key.
Migrations take a database lock, so instances can start together. PostgreSQL is the one shared
dependency: use a managed one with backups (and a connection pooler past a few hundred
connections) when you outgrow the compose setup.

## Backups

Back up PostgreSQL daily (`pg_dump`, or the provider's backups) and keep the master key apart
from them. The bucket only holds encrypted packages and downloads.
