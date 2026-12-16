//! The pipeline writes the version of the bundle format that the contract fixes.

#[test]
fn the_pipeline_writes_the_format_version_of_the_contract() {
    // Cargo runs the tests of the pipeline in `pipeline/`.
    let schema = std::fs::read("../contracts/bundle.schema.json")
        .expect("contracts/bundle.schema.json is readable");
    let schema: serde_json::Value =
        serde_json::from_slice(&schema).expect("contracts/bundle.schema.json is JSON");
    let contract = schema["properties"]["format_version"]["const"]
        .as_u64()
        .expect("the schema fixes format_version to an integer");
    assert_eq!(u64::from(schuss_pipeline::FORMAT_VERSION), contract);
}
