#!/bin/bash
# Setup script of the Claude Code cloud environment of Schuss (docs/cloud.md). On the Ubuntu 24.04
# of a cloud session, it installs the tools that `cargo xtask verify --mutants` runs, at the
# versions of .devcontainer/Dockerfile and with its checksums (checked by xtask/tests/ci_pins.rs).
#
# Run it as root. Safe to run again: a step whose pins have not changed is skipped.
# Exits 0 when every step ends well, and 1 with the name of the step that failed otherwise.
set -euo pipefail

# The pins. Those of the Dockerfile keep its names. Swift is its release, built for Ubuntu 24.04:
# the checksum of the Linux job of .github/workflows/ios.yml. A cargo tool is the binary of its
# release, where the Dockerfile builds it from source. rustup and Node come with its base images.
RUST_VERSION=1.100.1
RUST_NIGHTLY=nightly-2026-12-15
RUST_TARGETS="x86_64-unknown-linux-gnu wasm32-unknown-unknown aarch64-apple-ios aarch64-apple-ios-sim aarch64-linux-android x86_64-linux-android"
RUSTUP_VERSION=1.29.4
RUSTUP_SHA256=dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13
RUSTUP_HOME=/usr/local/rustup
CARGO_HOME=/usr/local/cargo
CARGO_NEXTEST_VERSION=0.9.154
CARGO_NEXTEST_SHA256=4168dffaa1d41dd9490c7027e4f59fe654d0a139cebcc96bf418d42c7c4b0e31
CARGO_DENY_VERSION=0.22.3
CARGO_DENY_SHA256=f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c
CARGO_AUDIT_VERSION=0.23.0
CARGO_AUDIT_SHA256=4f01c74ed84b2dffd0b1d37012a62cdf2a92c96e25bdf8eec7fcc0d4d3eb7811
CARGO_MUTANTS_VERSION=27.1.0
CARGO_MUTANTS_SHA256=dfe6dc37d0342c891d2829b5a695aa57c2d0edecef7e7d0399a30cc6e206411e
CARGO_FUZZ_VERSION=0.13.2
CARGO_FUZZ_SHA256=b5b704018b63e0f151c17a057ac53b5111e1db545d1b9f72fee79f08a545931c
WASM_BINDGEN_CLI_VERSION=0.2.130
WASM_BINDGEN_CLI_SHA256=9687f3bb551b9f66f37ed32a40d7913a00f7962db653054e56857bc306c3227f
CARGO_NDK_VERSION=4.1.2
CARGO_NDK_SHA256=9451622c4567e8abb2c8005001855e32901c0b716ccdd3a173a4375fd03426e1
NODE_VERSION=24.24.0
NODE_SHA256=e18f625c59096773a08eabc889e41a9b44a265478ca3ad36441b66f8216dde17
PLAYWRIGHT_VERSION=1.66.0
PLAYWRIGHT_BROWSERS_PATH=/opt/ms-playwright
JDK_VERSION=21.0.13.1+2
JDK_SHA256=bb8a93f9ae6e7a693b2b721e85dbeff26ae1a77447985a8d7afcdd9c7cf6222e
JAVA_HOME=/opt/jdk
ANDROID_CMDLINE_TOOLS=15859902
ANDROID_CMDLINE_TOOLS_SHA256=4e4c464f145a7512b57d088ac6c278c03c9eea610886b35a5e0804e74eedf583
ANDROID_PACKAGES="platforms;android-37.2 build-tools;36.0.0 ndk;28.2.13676358"
ANDROID_HOME=/opt/android-sdk
OSV_SCANNER_VERSION=2.7.1
OSV_SCANNER_SHA256=fb7dab19a8bd9bbe5c3189f09d4b7ee1820c9553a23bac202648a56efd2f6ee8
ACTIONLINT_VERSION=1.7.12
ACTIONLINT_SHA256=8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8
SHELLCHECK_VERSION=0.12.0
SHELLCHECK_SHA256=28827970d4166f58329182a0593f506ea54b40e34f18414ff43392baff9dc754
SWIFT_VERSION=6.4.4
SWIFT_SHA256=d43c5cd756284117b617ffc7a2bfa262073c2777eb13c26ef5f2fc68b6e28ef6

# What Rust, Swift (the list of the swift.org image for Ubuntu 24.04), the scripts of the
# repository (jq) and this script need of the system. Playwright installs the libraries of its
# browser itself.
APT_PACKAGES=(ca-certificates curl git jq unzip xz-utils gcc g++ make pkg-config binutils
    libc6-dev libcurl4-openssl-dev libedit2 libgcc-13-dev libpython3-dev libsqlite3-0
    libstdc++-13-dev libxml2-dev libncurses-dev libz3-dev tzdata zlib1g-dev)
LOGS=/var/log/schuss-cloud-setup
STAMPS=/var/lib/schuss-cloud-setup

die() {
    echo "setup: $*" >&2
    exit 1
}

# fetch URL SHA256 FILE: downloads FILE and checks it.
fetch() {
    curl -sSfL --retry 3 -o "$3" "$1"
    echo "$2  $3" | sha256sum -c --quiet -
}

# expose NAME: /usr/local/bin/NAME is the command NAME. A command of that name found earlier on
# the PATH would hide it: it is moved aside, and a link to the new one takes its place.
expose() {
    local found
    for _ in 1 2 3 4; do
        hash -r
        found=$(command -v "$1")
        if [[ "$found" -ef "/usr/local/bin/$1" ]]; then return; fi
        mv "$found" "$found.image"
        ln -s "/usr/local/bin/$1" "$found"
    done
    return 1
}

# link FILE...: each FILE is the command of its name.
link() {
    local file
    for file in "$@"; do
        ln -sfn "$file" "/usr/local/bin/${file##*/}"
        expose "${file##*/}"
    done
}

# release URL SHA256 BINARY...: installs the binaries of the archive of a release.
release() {
    local url=$1 sum=$2 dir binary
    shift 2
    dir=$(mktemp -d)
    fetch "$url" "$sum" "$dir/archive"
    tar -xf "$dir/archive" -C "$dir"
    for binary in "$@"; do
        install -m 755 "$(find "$dir" -type f -name "$binary")" "/usr/local/bin/$binary"
        expose "$binary"
    done
    rm -rf "$dir"
}

install_rust() {
    local dir
    dir=$(mktemp -d)
    # Under its own name: rustup reads what it is from the name it is called by.
    fetch "https://static.rust-lang.org/rustup/archive/$RUSTUP_VERSION/x86_64-unknown-linux-gnu/rustup-init" \
        "$RUSTUP_SHA256" "$dir/rustup-init"
    chmod 755 "$dir/rustup-init"
    RUSTUP_INIT_SKIP_PATH_CHECK=yes "$dir/rustup-init" -y --no-modify-path --profile minimal \
        --default-toolchain "$RUST_VERSION" --component rustfmt,clippy --target "${RUST_TARGETS// /,}"
    rm -rf "$dir"
    "$CARGO_HOME/bin/rustup" toolchain install "$RUST_NIGHTLY" --profile minimal
    "$CARGO_HOME/bin/rustup" default "$RUST_VERSION"
    # As in the Dockerfile: whoever runs the session writes the registry cache and the toolchains.
    chmod -R a+rwX "$RUSTUP_HOME" "$CARGO_HOME"
    link "$CARGO_HOME"/bin/*
}

# Node, then the browser of the end-to-end tests of web/, with its system libraries.
install_node() {
    local archive cache
    archive=$(mktemp)
    cache=$(mktemp -d)
    fetch "https://nodejs.org/dist/v$NODE_VERSION/node-v$NODE_VERSION-linux-x64.tar.xz" "$NODE_SHA256" "$archive"
    rm -rf /opt/node
    mkdir -p /opt/node
    tar -xJf "$archive" -C /opt/node --strip-components=1
    link /opt/node/bin/*
    npm_config_cache=$cache npx --yes "playwright@$PLAYWRIGHT_VERSION" install --with-deps --only-shell chromium
    chmod -R a+rX "$PLAYWRIGHT_BROWSERS_PATH"
    rm -rf "$archive" "$cache"
}

# The JDK, then the packages of the Android SDK, whose licences this accepts as the Dockerfile does.
install_android() {
    local archive packages
    archive=$(mktemp)
    read -ra packages <<< "$ANDROID_PACKAGES"
    fetch "https://github.com/adoptium/temurin21-binaries/releases/download/jdk-${JDK_VERSION/+/%2B}/OpenJDK21U-jdk_x64_linux_hotspot_${JDK_VERSION/+/_}.tar.gz" \
        "$JDK_SHA256" "$archive"
    rm -rf "$JAVA_HOME" "$ANDROID_HOME"
    mkdir -p "$JAVA_HOME" "$ANDROID_HOME/cmdline-tools"
    tar -xzf "$archive" -C "$JAVA_HOME" --strip-components=1
    # The JDK trusts what the Java of the system trusts: a proxy that signs with its own authority.
    if [[ -s /etc/ssl/certs/java/cacerts ]]; then
        ln -sf /etc/ssl/certs/java/cacerts "$JAVA_HOME/lib/security/cacerts"
    fi
    link "$JAVA_HOME"/bin/*
    fetch "https://dl.google.com/android/repository/commandlinetools-linux-${ANDROID_CMDLINE_TOOLS}_latest.zip" \
        "$ANDROID_CMDLINE_TOOLS_SHA256" "$archive"
    unzip -q "$archive" -d "$ANDROID_HOME/cmdline-tools"
    mv "$ANDROID_HOME/cmdline-tools/cmdline-tools" "$ANDROID_HOME/cmdline-tools/latest"
    rm "$archive"
    "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" --install "${packages[@]}" \
        < <(yes) > /dev/null
    chmod -R a+rX "$JAVA_HOME" "$ANDROID_HOME"
}

# In /opt/swift, off the PATH, as in the Dockerfile: only its `swift` is a command.
install_swift() {
    local archive
    archive=$(mktemp)
    fetch "https://download.swift.org/swift-${SWIFT_VERSION}-release/ubuntu2404/swift-${SWIFT_VERSION}-RELEASE/swift-${SWIFT_VERSION}-RELEASE-ubuntu24.04.tar.gz" \
        "$SWIFT_SHA256" "$archive"
    rm -rf /opt/swift
    mkdir -p /opt/swift
    tar -xzf "$archive" -C /opt/swift --strip-components=1
    rm "$archive"
    chmod -R a+rX /opt/swift
    link /opt/swift/usr/bin/swift
}

install_tools() {
    local scanner
    scanner=$(mktemp)
    fetch "https://github.com/google/osv-scanner/releases/download/v${OSV_SCANNER_VERSION}/osv-scanner_linux_amd64" \
        "$OSV_SCANNER_SHA256" "$scanner"
    install -m 755 "$scanner" /usr/local/bin/osv-scanner
    rm "$scanner"
    expose osv-scanner
    release "https://github.com/rhysd/actionlint/releases/download/v${ACTIONLINT_VERSION}/actionlint_${ACTIONLINT_VERSION}_linux_amd64.tar.gz" \
        "$ACTIONLINT_SHA256" actionlint
    release "https://github.com/koalaman/shellcheck/releases/download/v${SHELLCHECK_VERSION}/shellcheck-v${SHELLCHECK_VERSION}.linux.x86_64.tar.xz" \
        "$SHELLCHECK_SHA256" shellcheck
    release "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-$CARGO_NEXTEST_VERSION/cargo-nextest-$CARGO_NEXTEST_VERSION-x86_64-unknown-linux-gnu.tar.gz" \
        "$CARGO_NEXTEST_SHA256" cargo-nextest
    release "https://github.com/EmbarkStudios/cargo-deny/releases/download/$CARGO_DENY_VERSION/cargo-deny-$CARGO_DENY_VERSION-x86_64-unknown-linux-musl.tar.gz" \
        "$CARGO_DENY_SHA256" cargo-deny
    release "https://github.com/rustsec/rustsec/releases/download/cargo-audit/v$CARGO_AUDIT_VERSION/cargo-audit-x86_64-unknown-linux-musl-v$CARGO_AUDIT_VERSION.tgz" \
        "$CARGO_AUDIT_SHA256" cargo-audit
    release "https://github.com/sourcefrog/cargo-mutants/releases/download/v$CARGO_MUTANTS_VERSION/cargo-mutants-x86_64-unknown-linux-gnu.tar.gz" \
        "$CARGO_MUTANTS_SHA256" cargo-mutants
    release "https://github.com/rust-fuzz/cargo-fuzz/releases/download/$CARGO_FUZZ_VERSION/cargo-fuzz-$CARGO_FUZZ_VERSION-x86_64-unknown-linux-musl.tar.gz" \
        "$CARGO_FUZZ_SHA256" cargo-fuzz
    release "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$WASM_BINDGEN_CLI_VERSION/wasm-bindgen-$WASM_BINDGEN_CLI_VERSION-x86_64-unknown-linux-musl.tar.gz" \
        "$WASM_BINDGEN_CLI_SHA256" wasm-bindgen wasm-bindgen-test-runner wasm2es6js
    release "https://github.com/bbqsrc/cargo-ndk/releases/download/v$CARGO_NDK_VERSION/cargo-ndk-x86_64-unknown-linux-gnu-v$CARGO_NDK_VERSION.tgz" \
        "$CARGO_NDK_SHA256" cargo-ndk cargo-ndk-env cargo-ndk-runner cargo-ndk-test
}

# start NAME KEY: runs install_NAME in the background, unless it ended well with the same pins.
# A step that starts loses its stamp: one that fails half-way is never taken for installed.
start() {
    if [[ "$(cat "$STAMPS/$1" 2> /dev/null)" == "$2" ]]; then
        echo "setup: $1: already installed"
        return
    fi
    echo "setup: $1: installing, log in $LOGS/$1.log"
    rm -f "$STAMPS/$1"
    (
        set -x
        "install_$1"
        echo "$2" > "$STAMPS/$1"
    ) > "$LOGS/$1.log" 2>&1 &
    pids[$1]=$!
}

[[ "$(uname -sm)" == "Linux x86_64" ]] || die "this installs the tools of Linux x86_64 only"
[[ $EUID -eq 0 ]] || die "run it as root"
[[ ":$PATH:" == *:/usr/local/bin:* ]] || die "/usr/local/bin is not on the PATH"
export DEBIAN_FRONTEND=noninteractive RUSTUP_HOME CARGO_HOME JAVA_HOME ANDROID_HOME PLAYWRIGHT_BROWSERS_PATH
mkdir -p "$LOGS" "$STAMPS"

missing=()
for package in "${APT_PACKAGES[@]}"; do
    # shellcheck disable=SC2016 # A format of dpkg-query, not a variable of the shell.
    if [[ "$(dpkg-query -W -f '${db:Status-Status}' "$package" 2> /dev/null)" != installed ]]; then
        missing+=("$package")
    fi
done
if ((${#missing[@]})); then
    echo "setup: apt: installing ${missing[*]}"
    apt-get update > "$LOGS/apt.log" 2>&1 || die "apt-get update failed, see $LOGS/apt.log"
    apt-get install -y --no-install-recommends "${missing[@]}" >> "$LOGS/apt.log" 2>&1 \
        || die "apt-get install failed, see $LOGS/apt.log"
fi

declare -A pids=()
start rust "$RUSTUP_SHA256 $RUST_VERSION $RUST_NIGHTLY $RUST_TARGETS"
start node "$NODE_SHA256 $PLAYWRIGHT_VERSION"
start android "$JDK_SHA256 $ANDROID_CMDLINE_TOOLS_SHA256 $ANDROID_PACKAGES"
start swift "$SWIFT_SHA256"
start tools "$OSV_SCANNER_SHA256 $ACTIONLINT_SHA256 $SHELLCHECK_SHA256 $CARGO_NEXTEST_SHA256 $CARGO_DENY_SHA256 $CARGO_AUDIT_SHA256 $CARGO_MUTANTS_SHA256 $CARGO_FUZZ_SHA256 $WASM_BINDGEN_CLI_SHA256 $CARGO_NDK_SHA256"
failed=()
for step in "${!pids[@]}"; do
    if wait "${pids[$step]}"; then
        echo "setup: $step: installed"
    else
        failed+=("$step")
        echo "setup: $step: FAILED, the end of $LOGS/$step.log:" >&2
        tail -n 25 "$LOGS/$step.log" >&2
    fi
done
((${#failed[@]} == 0)) || die "these steps failed: ${failed[*]}"
echo "setup: done in ${SECONDS}s"
