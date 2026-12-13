# The portal API. Build from the repository root:
#   docker build -f deploy/api.Dockerfile -t romevi-portal-api .
FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY migrations migrations
# The docs the MCP server (/mcp) embeds at compile time (crates/api/build.rs).
COPY web/content web/content
COPY web/docs-pages web/docs-pages
RUN cargo build --release --locked -p romevi-portal-api --bin portal-api

FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --no-create-home portal
COPY --from=build /src/target/release/portal-api /usr/local/bin/portal-api
USER portal
ENV PORTAL_BIND=0.0.0.0:8080 \
    PORTAL_LOG_FORMAT=json
EXPOSE 8080
CMD ["portal-api", "serve"]
