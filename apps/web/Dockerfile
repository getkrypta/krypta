# apps/web/Dockerfile
# NOTE: build context must be the repo root (see infra/docker/docker-compose.yml).

# ---- WebAssembly stage ----
# The browser runs the Rust client core compiled to WebAssembly, built here
# from source like everything else in the image, so nothing prebuilt is
# trusted. It runs on the build machine's own platform: the output is the same
# wasm for every image architecture, so there is nothing to emulate. Pinned to
# the Rust minor release the build was tested with; the wasm is not claimed to
# be byte-reproducible.
FROM --platform=$BUILDPLATFORM oven/bun:1 AS bun-host
FROM --platform=$BUILDPLATFORM rust:1.100-slim-bookworm AS wasm
WORKDIR /app

# The tools first, above every COPY, so a source edit reuses them. The
# wasm-bindgen CLI must be the exact version packages/crypto/wasm/Cargo.toml
# links, which the build script checks, and compiling it takes minutes.
RUN rustup target add wasm32-unknown-unknown
RUN cargo install wasm-bindgen-cli --version =0.2.130 --locked
# Bun only to run the build script, so the image builds the core with the same
# checks and commands as every other build of the web app.
COPY --from=bun-host /usr/local/bin/bun /usr/local/bin/bun

# apps/cli is the Cargo workspace root, and packages/core,
# packages/forms-core, packages/crypto/wasm and packages/crypto/wasm-forms are
# its members, so cargo needs all five to resolve the workspace even though
# only the two wasm crates are built.
COPY apps/cli ./apps/cli
COPY packages/core ./packages/core
COPY packages/forms-core ./packages/forms-core
COPY packages/crypto/wasm ./packages/crypto/wasm
COPY packages/crypto/wasm-forms ./packages/crypto/wasm-forms
COPY packages/crypto/scripts ./packages/crypto/scripts
RUN cd packages/crypto && bun scripts/build-wasm.ts

# ---- Build stage ----
FROM oven/bun:1 AS build
WORKDIR /app

COPY package.json bun.lock ./
COPY apps/web/package.json ./apps/web/package.json
COPY packages/crypto/package.json ./packages/crypto/package.json
RUN bun install --frozen-lockfile

COPY apps/web ./apps/web
COPY packages/crypto ./packages/crypto
# The one file of the core the web app reads as source: the form format's
# shared data (question types, layouts, limits), which several modules in
# apps/web/lib import so the browser and the core cannot disagree on it.
COPY packages/forms-core/form-format.json ./packages/forms-core/form-format.json
# The core the stage above built. The web app's prebuild would build it again,
# with no Rust toolchain in this stage; this setting makes it check that the
# copied files are present instead.
COPY --from=wasm /app/packages/crypto/src/generated ./packages/crypto/src/generated
ENV KRYPTA_WASM_PREBUILT=1

WORKDIR /app/apps/web
# The only build input left, and it defaults to the relative same-origin form
# so an image built with no arguments works on any domain. Next compiles a
# NEXT_PUBLIC_ value into the browser bundle, so an absolute value here would
# send every user of this image to whichever host built it. Pass one only for
# a cross-origin layout, which is what the local smoke stack has: web on 3000
# calling an API on 8080. SITE_URL is not here on purpose; it is read on the
# server at runtime.
ARG NEXT_PUBLIC_API_BASE=/api/v1
ENV NEXT_PUBLIC_API_BASE=$NEXT_PUBLIC_API_BASE
RUN bun run build

# ---- Runtime stage ----
FROM oven/bun:1 AS runtime
WORKDIR /app

COPY --from=build --chown=10001:10001 /app /app

# The same value again for the server side: proxy.ts derives the CSP
# connect-src from it at request time, which the bundle does not carry.
ARG NEXT_PUBLIC_API_BASE=/api/v1
ENV NEXT_PUBLIC_API_BASE=$NEXT_PUBLIC_API_BASE

WORKDIR /app/apps/web
# Non-root, matching the API image. The tree is owned by the same UID because
# Next writes its image cache under .next at runtime, and bun looks for a
# writable HOME even when it has nothing to install.
ENV HOME=/tmp
USER 10001:10001
EXPOSE 3000
CMD ["bun", "run", "start"]
