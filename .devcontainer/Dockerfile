# Schuss development image, for the Coder workspace. The CI installs the same versions instead
# (docs/decisions/0004-ci-sans-image-commune.md).
# Versions are pinned: Rust matches rust-toolchain.toml, Node matches the CI workflows,
# cargo tools match the commands of `cargo xtask verify`. Images are pinned by the digest of
# their multi-platform index (checked by xtask/tests/ci_pins.rs).
FROM node:24.24.0-bookworm-slim@sha256:115c0283a4266dd3efe6c0cd3841738842d8fd66fb8b4fd2eebbaee2ff7d27b8 AS node

FROM rust:1.100.1-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85

COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
    && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx

RUN rustup component add rustfmt clippy
# The targets of `cargo xtask no-std`, as in .github/workflows/rust.yml (checked by
# xtask/tests/ci_pins.rs).
RUN rustup target add x86_64-unknown-linux-gnu wasm32-unknown-unknown aarch64-apple-ios \
        aarch64-apple-ios-sim aarch64-linux-android x86_64-linux-android
# The nightly of `cargo xtask fuzz`, xtask::fuzz::NIGHTLY, as in .github/workflows/nightly.yml
# (checked by xtask/tests/ci_pins.rs). The stable toolchain stays the default.
RUN rustup toolchain install nightly-2026-12-15 --profile minimal

# wasm-bindgen-cli has the version of the wasm-bindgen crate in Cargo.lock, as in
# .github/workflows/ffi.yml (checked by xtask/tests/ci_pins.rs).
RUN cargo install --locked \
        cargo-nextest@0.9.154 \
        cargo-deny@0.22.3 \
        cargo-audit@0.23.0 \
        cargo-mutants@27.1.0 \
        cargo-fuzz@0.13.2 \
        wasm-bindgen-cli@0.2.130 \
    && rm -rf /usr/local/cargo/registry /usr/local/cargo/git

# actionlint and shellcheck: same versions and checksums as .github/workflows/repo.yml
ARG ACTIONLINT_VERSION=1.7.12
ARG ACTIONLINT_SHA256=8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8
ARG SHELLCHECK_VERSION=0.12.0
ARG SHELLCHECK_SHA256=28827970d4166f58329182a0593f506ea54b40e34f18414ff43392baff9dc754
RUN curl -sSfL -o /tmp/actionlint.tgz \
        "https://github.com/rhysd/actionlint/releases/download/v${ACTIONLINT_VERSION}/actionlint_${ACTIONLINT_VERSION}_linux_amd64.tar.gz" \
    && echo "${ACTIONLINT_SHA256}  /tmp/actionlint.tgz" | sha256sum -c - \
    && tar -xzf /tmp/actionlint.tgz -C /usr/local/bin actionlint \
    && curl -sSfL -o /tmp/shellcheck.txz \
        "https://github.com/koalaman/shellcheck/releases/download/v${SHELLCHECK_VERSION}/shellcheck-v${SHELLCHECK_VERSION}.linux.x86_64.tar.xz" \
    && echo "${SHELLCHECK_SHA256}  /tmp/shellcheck.txz" | sha256sum -c - \
    && tar -xJf /tmp/shellcheck.txz -C /usr/local/bin --strip-components=1 \
        "shellcheck-v${SHELLCHECK_VERSION}/shellcheck" \
    && rm /tmp/actionlint.tgz /tmp/shellcheck.txz

# The browser of the end-to-end tests of web/: Chromium's headless shell and its system libraries,
# for the version of @playwright/test in web/package-lock.json, as .github/workflows/web.yml
# installs it (checked by xtask/tests/ci_pins.rs). Shared by every user of the workspace.
ENV PLAYWRIGHT_BROWSERS_PATH=/opt/ms-playwright
RUN npx --yes playwright@1.66.0 install --with-deps --only-shell chromium \
    && chmod -R a+rX /opt/ms-playwright \
    && rm -rf /root/.npm /var/lib/apt/lists/*

# Swift for Linux, which runs `swift format` and `swift test` on ios/: the release of the Linux job
# of .github/workflows/ios.yml, here for Debian 12 (checked by xtask/tests/ci_pins.rs), with the
# system libraries of the swift.org image for Debian 12. In /opt/swift, off the PATH: only its
# `swift`, linked into /usr/local/bin, finds `swift test`, `swift run` and `swift format` next to
# itself; the clang, lld and LLVM tools of the toolchain stay off the PATH.
ARG SWIFT_VERSION=6.4.4
ARG SWIFT_SHA256=15e73fd753ee52587b779ecde8bb0635ad96e6eb5fb21d5e6216a41f009b64aa
RUN apt-get update \
    && apt-get install -y --no-install-recommends binutils libicu-dev libcurl4-openssl-dev \
        libedit-dev libsqlite3-dev libncurses-dev libpython3-dev libxml2-dev pkg-config \
        uuid-dev tzdata git gcc libstdc++-12-dev \
    && rm -rf /var/lib/apt/lists/* \
    && curl -sSfL -o /tmp/swift.tar.gz \
        "https://download.swift.org/swift-${SWIFT_VERSION}-release/debian12/swift-${SWIFT_VERSION}-RELEASE/swift-${SWIFT_VERSION}-RELEASE-debian12.tar.gz" \
    && echo "${SWIFT_SHA256}  /tmp/swift.tar.gz" | sha256sum -c - \
    && mkdir -p /opt/swift \
    && tar -xzf /tmp/swift.tar.gz -C /opt/swift --strip-components=1 \
    && rm /tmp/swift.tar.gz \
    && chmod -R a+rX /opt/swift \
    && ln -s /opt/swift/usr/bin/swift /usr/local/bin/swift

# The workspace runs as the unprivileged `coder` user, and its copies share one cargo home:
# let it write the registry cache and the toolchains there. The image holds no secret.
RUN chmod -R a+rwX /usr/local/cargo /usr/local/rustup
