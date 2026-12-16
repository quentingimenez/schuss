//! `uniffi-bindgen <library> <out-dir>`: writes the bindings of the library of this crate,
//! Kotlin in `<out-dir>/kotlin` and Swift in `<out-dir>/swift`, unformatted. It reads the API in
//! the library (UniFFI's library mode). Built with the `cli` feature only, never in an app.
//!
//! UniFFI looks for the UDL of a crate in its `src/`. The UDL of this one is the contract,
//! `contracts/schuss.udl`: `Contract` points UniFFI at it. Nothing else is read: no
//! `uniffi.toml`, no `cargo metadata`.

use std::process::ExitCode;

use camino::Utf8PathBuf;
use uniffi_bindgen::bindings::{GenerateOptions, TargetLanguage, generate_with_bindgen_paths};
use uniffi_bindgen::{BindgenPaths, BindgenPathsLayer};

/// The UDL of the library: the contract.
const UDL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../contracts/schuss.udl");

/// Gives UniFFI the contract as the UDL of this crate, and nothing else.
struct Contract;

impl BindgenPathsLayer for Contract {
    fn get_udl_path(&self, crate_name: &str, udl_name: &str) -> Option<Utf8PathBuf> {
        (crate_name == "schuss_ffi" && udl_name == "schuss").then(|| Utf8PathBuf::from(UDL))
    }
}

/// The languages, each with the directory of `<out-dir>` it goes to.
const LANGUAGES: [(TargetLanguage, &str); 2] = [
    (TargetLanguage::Kotlin, "kotlin"),
    (TargetLanguage::Swift, "swift"),
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [library, out_dir] = args.as_slice() else {
        eprintln!("usage: uniffi-bindgen <library> <out-dir>");
        return ExitCode::from(2);
    };
    for (language, dir) in LANGUAGES {
        let mut paths = BindgenPaths::default();
        paths.add_layer(Contract);
        let options = GenerateOptions {
            languages: vec![language],
            source: Utf8PathBuf::from(library),
            features: Vec::new(),
            all_features: false,
            no_default_features: false,
            target: None,
            out_dir: Utf8PathBuf::from(out_dir).join(dir),
            config_override: None,
            format: false,
            crate_filter: None,
            metadata_no_deps: false,
        };
        if let Err(error) = generate_with_bindgen_paths(options, paths) {
            eprintln!("uniffi-bindgen: {error:?}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::{BindgenPathsLayer, Contract, UDL};

    #[test]
    fn the_contract_is_the_udl_of_this_crate_alone() {
        let udl = Contract.get_udl_path("schuss_ffi", "schuss");
        assert_eq!(udl.as_deref().map(camino::Utf8Path::as_str), Some(UDL));
        assert!(std::path::Path::new(UDL).is_file(), "{UDL}");
        assert_eq!(Contract.get_udl_path("other_crate", "schuss"), None);
        assert_eq!(Contract.get_udl_path("schuss_ffi", "other"), None);
    }
}
