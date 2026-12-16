//! The core of Schuss: the logic that the iPhone, Android and web apps and the pipeline share.
//!
//! The core is pure: it reads no file, network, clock or environment, and starts no process or
//! thread, when it runs or when it compiles. Its callers give it bytes and times
//! (docs/decisions/0007-coeur-no-std.md).
//! - Its own code: `xtask/tests/core_purity.rs` reads every token of `core/src`, whatever the
//!   `cfg`. It refuses the name `std`, the macros that read the machine that compiles (`env!`,
//!   `include!`…), `#[path]`, `unsafe` and any `extern` but `extern crate alloc;`, and it
//!   requires the attribute below. Out of tests, the core can then reach nothing but `core`,
//!   `alloc` and its dependencies.
//! - Its dependencies: the orchestrator approves each one after reading its source.
//!   `cargo xtask no-std` builds them without `std` for each target of the apps, in dev and in
//!   release.
//!
//! Swift, Kotlin and the web reach the core through the API of `contracts/schuss.udl`.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

/// The version of the core: the version of the workspace, in the root `Cargo.toml`, which
/// `core/tests/version.rs` compares with it.
#[must_use]
pub fn core_version() -> &'static str {
    "0.0.0"
}
