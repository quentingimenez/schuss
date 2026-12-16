//! The core of Schuss: the logic that the iPhone, Android and web apps and the pipeline share.
//!
//! The core is pure: it reads no file, network, clock or environment, and starts no process or
//! thread. Its callers give it bytes and times. `core/clippy.toml` refuses the ways out of `std`,
//! and the attribute below forbids allowing them. Swift, Kotlin and the web reach the core
//! through the API of `contracts/schuss.udl`.

#![forbid(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::print_stdout,
    clippy::print_stderr
)]

/// The version of the core: the version of the workspace, in the root `Cargo.toml`.
#[must_use]
pub fn core_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
