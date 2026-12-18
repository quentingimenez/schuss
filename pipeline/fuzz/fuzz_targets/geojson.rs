//! Fuzzes the reader of the `GeoJSON` of `OpenSkiMap` and the graph built from it: the same bytes
//! are the ski areas, the runs and the lifts of the ski area `a1`. Nothing may panic.
//! `pipeline/tests/fuzz_seeds.rs` replays the seeds of `seeds/geojson/` with the same call.

#![no_main]

use libfuzzer_sys::fuzz_target;
use schuss_pipeline::{Options, bundle};

/// The options of `pipeline/tests/common/mod.rs`.
const OPTIONS: Options<'static> = Options {
    area: "a1",
    country: "CL",
    timezone: "America/Santiago",
    emergency_number: "131",
    difficulty_convention: "europe",
    generated_at: "2026-12-16T00:00:00Z",
};

fuzz_target!(|data: &[u8]| {
    let _ = bundle(data, data, data, &OPTIONS, std::io::sink());
});
