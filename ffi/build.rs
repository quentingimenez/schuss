//! Generates the scaffolding of the contract, `contracts/schuss.udl`, that `src/lib.rs` includes.
//!
//! The crate name is given: UniFFI would otherwise look for it in the `Cargo.toml` above the
//! UDL's directory, the workspace's, which has no package.

#![allow(
    clippy::expect_used,
    reason = "a build script reports a failure by panicking, and cargo shows the message"
)]

fn main() {
    uniffi::generate_scaffolding_for_crate("../contracts/schuss.udl", "schuss_ffi")
        .expect("contracts/schuss.udl gives the scaffolding of schuss_ffi");
}
