# syntax=docker/dockerfile:1

# The rules engine compiled to WebAssembly, for games played in the browser.
FROM rust:1.100-bookworm AS engine
WORKDIR /app
RUN rustup target add wasm32-unknown-unknown
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,id=engine-build,target=/usr/local/cargo/build \
    --mount=type=cache,id=engine-target,target=/app/target \
    cargo build --locked --package=open7-wasm --target=wasm32-unknown-unknown --profile=wasm \
    && cp target/wasm32-unknown-unknown/wasm/open7_wasm.wasm /engine.wasm

FROM node:24-bookworm-slim AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
# This stage has no Rust, so Vite uses the engine built above.
COPY --from=engine /engine.wasm resources/js/lib/engine.wasm
# Vite bakes these into the bundle, so the browser knows where Reverb is.
ARG VITE_REVERB_APP_KEY
ARG VITE_REVERB_HOST
ARG VITE_REVERB_PORT=443
ARG VITE_REVERB_SCHEME=https
# Optional Sentry error reporting. The auth token is a build secret so it stays out of the image.
ARG VITE_SENTRY_DSN
ARG SENTRY_ORG
ARG SENTRY_PROJECT
RUN --mount=type=secret,id=sentry_auth_token,env=SENTRY_AUTH_TOKEN npm run build

FROM rust:1.100-bookworm AS server
WORKDIR /app
COPY . .
# .cargo/config.toml puts intermediate artifacts in Cargo's home (build-dir), so cache that as well as target/.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/build \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked && cp target/release/open7 /usr/local/bin/open7

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --uid 1000 open7
WORKDIR /app
COPY --from=server /usr/local/bin/open7 /usr/local/bin/open7
COPY --from=assets /app/public ./public
COPY resources/views ./resources/views
RUN mkdir -p storage/app storage/logs && chown -R open7:open7 storage
USER open7
ENV APP_BASE_PATH=/app SERVER_HOST=0.0.0.0 SERVER_PORT=8000
EXPOSE 8000
ENTRYPOINT ["open7"]
