//! The core of Schuss for Swift and Kotlin: the API of `contracts/schuss.udl`, through UniFFI.
//!
//! `build.rs` generates the scaffolding of the UDL, which this crate includes: the C functions
//! that the Kotlin and Swift bindings of `ffi/bindings/` call. The types of the UDL are defined
//! here, apart from the core, which never depends on UniFFI; each one will convert from its
//! counterpart of the core with `From`.
//!
//! Today the core gives its version only. Until it reads bundles (the core's task of wave 1),
//! `open_bundle` refuses every bundle as `Malformed`, and a [`Resort`] cannot exist: its field is
//! of a type without values. The ffi task of wave 1 wires both to the core.
//!
//! UniFFI catches a panic at the boundary and turns it into an error of the bindings, which needs
//! `panic = "unwind"`, the default. The core never panics on any input: its fuzz target on
//! `open_bundle` checks that from wave 1.
//!
//! The code of the crate is in `api`, which forbids unsafe code. The scaffolding exports its C
//! functions with `#[unsafe(no_mangle)]`: `Cargo.toml` denies unsafe code instead of forbidding
//! it, and the module `scaffolding` alone allows it. It includes the scaffolding and holds
//! nothing else, which `tests/lints.rs` checks.

mod api;

pub use api::{
    BoundingBox, BundleError, Connectivity, DifficultyConvention, Resort, ResortSummary,
    core_version, open_bundle,
};

#[allow(
    unsafe_code,
    reason = "the scaffolding of UniFFI exports its C functions with #[unsafe(no_mangle)]"
)]
mod scaffolding {
    use super::{
        BoundingBox, BundleError, Connectivity, DifficultyConvention, Resort, ResortSummary,
        core_version, open_bundle,
    };

    uniffi::include_scaffolding!("schuss");
}

// The code that the scaffolding derives for the types of `api` names `crate::UniFfiTag`.
use scaffolding::UniFfiTag;
