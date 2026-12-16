//! Any bytes given to `open_bundle`: it never panics, and a bundle it accepts has a bounding box
//! that is not inverted. `core/tests/fuzz_seeds.rs` replays the seeds the same way.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(resort) = schuss_core::open_bundle(data) {
        let bbox = resort.summary().bbox;
        assert!(bbox.west <= bbox.east && bbox.south <= bbox.north);
    }
});
