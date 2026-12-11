# The portal website, served by Caddy, which also terminates TLS and proxies /api to the API.
#   docker build -f deploy/web.Dockerfile -t leonidamp-portal-web .
FROM node:24-alpine AS build
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build

FROM caddy:2-alpine
COPY deploy/Caddyfile /etc/caddy/Caddyfile
COPY --from=build /web/dist /srv/web
