# syntax=docker/dockerfile:1
ARG BASE_REGISTRY=registry.muyangxinghe.com/aivexis/base
ARG BASE_VERSION=1
FROM ${BASE_REGISTRY}:build-${BASE_VERSION} AS toolchain

FROM toolchain AS frontend
WORKDIR /src/web
COPY web/package*.json ./
RUN --mount=type=cache,target=/root/.npm npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build

FROM toolchain AS backend
COPY Cargo.toml Cargo.lock ./
COPY app/ app/
RUN --mount=type=cache,target=/opt/cargo/registry --mount=type=cache,target=/src/target \
    CARGO_PROFILE_RELEASE_STRIP=symbols cargo build --release --locked -j 6 \
    && install -D target/release/aivexis /out/aivexis

FROM ${BASE_REGISTRY}:runtime-${BASE_VERSION}
COPY --from=frontend /src/web/dist /srv/aivexis
COPY --from=backend /out/aivexis /usr/local/bin/aivexis
