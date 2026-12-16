//! The core of Schuss: the logic that the iPhone, Android and web apps and the pipeline share.
//!
//! The core is pure: it reads no file, network, clock or environment, and starts no process or
//! thread, when it runs or when it compiles. Its callers give it bytes and times.
//! - It is `no_std`, with `alloc`; only its tests have `std`. `cargo xtask no-std` builds it
//!   against a sysroot without `std`, for each target the apps ship and test on, in dev and in
//!   release.
//! - It has no unsafe code: an `extern "C"` block would reach the C library without `std`.
//! - It reads nothing at compile time: `core/clippy.toml` refuses `env!`, `option_env!`,
//!   `include!`, `include_str!` and `include_bytes!`, and the attribute below forbids allowing
//!   them. The xtask tests check that neither the core nor its dependencies have a build script
//!   or a proc-macro, that the core has no feature, and that no other member of the workspace
//!   turns on a feature of its dependencies.
//!
//! Swift, Kotlin and the web reach the core through the API of `contracts/schuss.udl`.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code, clippy::disallowed_macros)]

extern crate alloc;

/// The version of the core: the version of the workspace, in the root `Cargo.toml`, which
/// `core/tests/version.rs` compares with it.
#[must_use]
pub fn core_version() -> &'static str {
    "0.0.0"
}
