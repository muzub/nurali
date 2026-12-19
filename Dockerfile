# syntax=docker/dockerfile:1

# ---------------------------------------------------------------------------
# Stage 1: build frontend assets (public/build) with Node 24
# ---------------------------------------------------------------------------
FROM node:24-bookworm-slim AS frontend
WORKDIR /app

COPY package.json package-lock.json .npmrc ./
RUN npm ci

COPY tsconfig.json vite.config.ts ./
COPY resources ./resources
COPY public ./public
RUN npm run build

# ---------------------------------------------------------------------------
# Stage 2: build the production Rust binary (migrations/seeders embedded)
# ---------------------------------------------------------------------------
FROM rust:1.100-bookworm AS builder
WORKDIR /app

# database/ is needed at compile time: migrations/schema are embedded by
# macros and database/seeders is included from src/lib.rs.
COPY Cargo.toml Cargo.lock build.rs ./
COPY database ./database
COPY src ./src

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp /app/target/release/nuralink /app/nuralink-release

# ---------------------------------------------------------------------------
# Stage 3: minimal runtime image (non-root, no build tooling, no secrets)
# ---------------------------------------------------------------------------
FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 app \
    && useradd --system --uid 10001 --gid app --home-dir /app --shell /usr/sbin/nologin app

WORKDIR /app

COPY --from=builder /app/nuralink-release /app/nuralink
COPY --from=frontend /app/public /app/public
COPY resources/views ./resources/views
COPY storage ./storage
COPY docker/entrypoint.sh /usr/local/bin/entrypoint.sh

RUN chmod +x /app/nuralink /usr/local/bin/entrypoint.sh \
    && mkdir -p /app/uploads /app/storage/app /app/storage/logs \
        /app/storage/framework/cache /app/storage/framework/sessions /app/storage/framework/views \
    && chown -R app:app /app/uploads /app/storage

ENV APP_ENV=production \
    APP_BASE_PATH=/app \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000

USER app
EXPOSE 8000

HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD h="${APP_URL#*://}"; h="${h%%/*}"; curl -fsS -H "Host: ${h:-localhost}" http://127.0.0.1:8000/up >/dev/null || exit 1

ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
CMD ["./nuralink"]
