//! The core of Schuss: the logic that the iPhone, Android and web apps and the pipeline share.
//!
//! The core is pure: it reads no file, network, clock or environment, and starts no process or
//! thread, when it runs or when it compiles. Its callers give it bytes and times
//! (docs/decisions/0007-coeur-no-std.md).
//! - Its own code: `xtask/tests/core_purity.rs` scans every token of `core/src`, whatever the
//!   `cfg`. It refuses the name `std`, the names of the macros that read the machine that
//!   compiles (`env`, `include`…), `path`, `unsafe`, any `extern` but `extern crate alloc;` and
//!   any attribute but the ordinary ones, and it requires the attribute below. The scan does not
//!   expand macros nor resolve names: it refuses names, wherever they are. It does not see the
//!   code of the dependencies, nor the flags of a build.
//! - Its dependencies: the orchestrator approves each one after reading its source.
//!   `cargo xtask no-std` builds them without `std` for each target of the apps, in dev and in
//!   release.
//!
//! Swift, Kotlin and the web reach the core through the API of `contracts/schuss.udl`.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

mod bundle;
mod connectivity;
mod formats;
mod json;
mod schema;

pub use bundle::{
    BoundingBox, BundleError, DifficultyConvention, Resort, ResortSummary, open_bundle,
};
pub use connectivity::Connectivity;

/// The version of the core: the version of the workspace, in the root `Cargo.toml`, which
/// `core/tests/version.rs` compares with it.
#[must_use]
pub fn core_version() -> &'static str {
    "0.0.0"
}
