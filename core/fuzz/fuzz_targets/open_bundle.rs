//! Any bytes given to `open_bundle`, checked by the oracle of `src/lib.rs`, which
//! `core/tests/fuzz_seeds.rs` runs on the seeds.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| schuss_core_fuzz::check_open_bundle(data));
