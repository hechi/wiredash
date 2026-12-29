# syntax=docker/dockerfile:1

# ---- Frontend: static export of the Next.js app ----
FROM node:20-alpine AS frontend
WORKDIR /frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

# ---- Backend: Rust release binary ----
FROM rust:1-bookworm AS backend
WORKDIR /backend
COPY backend/Cargo.toml backend/Cargo.lock ./
# Build the dependencies first so they stay cached when only the sources change.
RUN mkdir src && echo 'fn main() {}' > src/main.rs && echo '' > src/lib.rs \
    && cargo build --release \
    && rm -rf src target/release/deps/wiredash* target/release/wiredash* target/release/.fingerprint/wiredash-backend-*
COPY backend/src ./src
# Source mtimes can be older than the dummy build; touch them so cargo rebuilds the crate.
RUN find src -type f -exec touch {} + && cargo build --release --locked

# ---- Runtime ----
FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /data --shell /usr/sbin/nologin wiredash \
    && mkdir -p /data /app/public && chown wiredash /data
COPY --from=backend /backend/target/release/wiredash-backend /app/wiredash
COPY --from=frontend /frontend/out /app/public
ENV PORT=4817 DATABASE_PATH=/data/wiredash.db FRONTEND_DIR=/app/public
USER wiredash
EXPOSE 4817
VOLUME /data
HEALTHCHECK --interval=15s --timeout=3s --start-period=10s --retries=3 CMD ["/app/wiredash", "healthcheck"]
ENTRYPOINT ["/app/wiredash"]
