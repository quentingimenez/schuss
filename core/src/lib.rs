//! The core of Schuss: the logic that the iPhone, Android and web apps and the pipeline share.
//!
//! The core is pure: it reads no file, network, clock or environment, and starts no process or
//! thread. Its callers give it bytes and times. The compiler enforces it: the crate is `no_std`,
//! with `alloc`, and `cargo xtask verify` builds it for `wasm32v1-none`, a target without `std`,
//! so neither the core nor its dependencies can reach `std`. Its tests may use `std`. Swift,
//! Kotlin and the web reach the core through the API of `contracts/schuss.udl`.

#![cfg_attr(not(test), no_std)]

extern crate alloc;

/// The version of the core: the version of the workspace, in the root `Cargo.toml`.
#[must_use]
pub fn core_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
