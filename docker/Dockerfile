# Linux development image: the engine and Flashboard's toolchains at the repo's versions.
# Keep in step with rust-toolchain.toml and dashboard/package.json.
FROM node:22-bookworm-slim AS node

FROM rust:1.95.0-bookworm

# python3 runs the scripts/ tests; the rest are Tauri's Linux build dependencies.
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        python3 \
        libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev \
        libxdo-dev libssl-dev pkg-config file \
    && rm -rf /var/lib/apt/lists/*

COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
    && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx \
    && npm install -g pnpm@10.34.4

RUN rustup component add clippy rustfmt

# Chromium for `pnpm test:screens`; the version matches @playwright/test.
ENV PLAYWRIGHT_BROWSERS_PATH=/ms-playwright
RUN npx -y playwright@1.61.1 install --with-deps chromium \
    && rm -rf /var/lib/apt/lists/* /root/.npm

# Not root: permission tests would pass for the wrong reason. The directories exist here so
# that the named volumes mounted on them start out owned by this user.
RUN useradd --create-home --uid 1000 --shell /bin/bash dev \
    && mkdir -p /work/target /work/dashboard/node_modules /pnpm/store /usr/local/cargo/registry \
    && chown -R dev:dev /work /pnpm /usr/local/cargo/registry \
    && git config --system --add safe.directory /work

ENV npm_config_store_dir=/pnpm/store
USER dev
WORKDIR /work
