//! The API of the web, `wasm/bindings/schuss_wasm.d.ts`, is the API of `contracts/schuss.udl`: the
//! same functions, types, fields, variants and nullability. Each side becomes a sorted list of
//! declarations written in TypeScript, and the two lists are compared. The UDL is read by
//! `uniffi_udl`, as UniFFI reads it; the declarations by the small reader below.
//!
//! How the UDL maps to TypeScript, with the names of UniFFI:
//! - functions, methods, arguments and fields in lower camel case; types and variants as written;
//! - `string` is `string`; `u32` and `f64` are `number`; `bytes` is `Uint8Array | number[]`, what
//!   wasm-bindgen takes for bytes; `T?` is `T | undefined`; `sequence<T>` is `T[]`;
//! - a dictionary is a class with a readonly field per member; an interface, a class with its
//!   methods; an enum, a union of its variants as strings;
//! - an error is a class with a readonly `variant`, of the union `<error>Variant` of its variants,
//!   and a readonly field `T | undefined` for each field of its variants;
//! - a function that throws says `@throws {<error>}` in its doc.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers of these tests: a failed unwrap fails the test"
)]

use uniffi_meta::{EnumShape, FieldMetadata, FnParamMetadata, Metadata, Type};

const UDL: &str = include_str!("../../contracts/schuss.udl");
const DTS: &str = include_str!("../../wasm/bindings/schuss_wasm.d.ts");

/// `emergency_number` as `emergencyNumber`.
fn camel(name: &str) -> String {
    let mut parts = name.split('_');
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |mut camel, part| {
        let mut chars = part.chars();
        camel.extend(chars.next().map(|c| c.to_ascii_uppercase()));
        camel.push_str(chars.as_str());
        camel
    })
}

fn ts(ty: &Type) -> String {
    match ty {
        Type::String => "string".to_owned(),
        Type::UInt32 | Type::Float64 => "number".to_owned(),
        Type::Bytes => "Uint8Array | number[]".to_owned(),
        Type::Optional { inner_type } => format!("{} | undefined", ts(inner_type)),
        Type::Sequence { inner_type } => format!("{}[]", ts(inner_type)),
        Type::Record { name, .. } | Type::Enum { name, .. } | Type::Object { name, .. } => {
            name.clone()
        }
        other => panic!("the parity test does not map {other:?}: add it"),
    }
}

/// `name(arg: T, …): R`.
fn signature(name: &str, inputs: &[FnParamMetadata], output: Option<&Type>) -> String {
    let inputs: Vec<String> = inputs
        .iter()
        .map(|input| format!("{}: {}", camel(&input.name), ts(&input.ty)))
        .collect();
    let output = output.map_or_else(|| "void".to_owned(), ts);
    format!("{}({}): {output}", camel(name), inputs.join(", "))
}

fn union(name: &str, variants: impl Iterator<Item = String>) -> String {
    let variants: Vec<String> = variants.map(|variant| format!("\"{variant}\"")).collect();
    format!("type {name} = {}", variants.join(" | "))
}

fn field(owner: &str, field: &FieldMetadata, ty: &str) -> String {
    format!("{owner}.{}: readonly {ty}", camel(&field.name))
}

/// The declarations of a UDL, written in TypeScript, sorted.
fn from_udl(udl: &str) -> Vec<String> {
    let group = uniffi_udl::parse_udl(udl, "schuss_ffi").unwrap();
    let mut found = Vec::new();
    for item in group.items {
        match item {
            Metadata::Namespace(_) | Metadata::UdlFile(_) => {}
            Metadata::Func(func) => {
                let name = camel(&func.name);
                let declared = signature(&func.name, &func.inputs, func.return_type.as_ref());
                found.push(format!("function {declared}"));
                found.extend(
                    func.throws
                        .map(|error| format!("{name} throws {}", ts(&error))),
                );
            }
            Metadata::Object(object) => found.push(format!("class {}", object.name)),
            Metadata::Method(method) => {
                let declared = signature(&method.name, &method.inputs, method.return_type.as_ref());
                found.push(format!("{}.{declared}", method.self_name));
                assert!(method.throws.is_none(), "a method that throws: map it");
            }
            Metadata::Record(record) => {
                found.push(format!("class {}", record.name));
                for member in &record.fields {
                    found.push(field(&record.name, member, &ts(&member.ty)));
                }
            }
            Metadata::Enum(item) if item.shape == EnumShape::Enum => {
                for variant in &item.variants {
                    let name = format!("{}::{}", item.name, variant.name);
                    assert!(
                        variant.fields.is_empty(),
                        "the variant {name} has fields: map it"
                    );
                }
                let variants = item.variants.iter().map(|variant| variant.name.clone());
                found.push(union(&item.name, variants));
            }
            Metadata::Enum(error) => {
                let name = &error.name;
                found.push(format!("class {name}"));
                found.push(format!("{name}.variant: readonly {name}Variant"));
                let variants = error.variants.iter().map(|variant| variant.name.clone());
                found.push(union(&format!("{name}Variant"), variants));
                for member in error.variants.iter().flat_map(|variant| &variant.fields) {
                    let declared = field(name, member, &format!("{} | undefined", ts(&member.ty)));
                    if !found.contains(&declared) {
                        found.push(declared);
                    }
                }
            }
            other => panic!("the parity test does not map {other:?}: add it"),
        }
    }
    found.sort();
    found
}

/// What wasm-bindgen declares for every module: its classes' memory management and the
/// loading of the module.
const GLUE: [&str; 3] = [
    "private constructor();",
    "free(): void;",
    "[Symbol.dispose](): void;",
];
const GLUE_TYPES: [&str; 2] = ["InitInput", "SyncInitInput"];

/// The declarations of TypeScript declarations, written as [`from_udl`] writes them, sorted.
fn from_dts(dts: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut class: Option<&str> = None;
    let mut glue = false;
    let mut throws: Option<&str> = None;
    for line in dts.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("* @throws {") {
            throws = Some(rest.split_once('}').expect("@throws {Error}").0);
        }
        if line.is_empty() || line.starts_with("/*") || line.starts_with('*') {
            continue;
        }
        let declared = line.strip_suffix(';').unwrap_or(line);
        if glue || class.is_some() && line == "}" {
            glue = glue && line != "}";
            class = None;
        } else if let Some(owner) = class {
            if GLUE.contains(&line) {
                continue;
            }
            let member = declared.strip_prefix("readonly ").map_or_else(
                || format!("{owner}.{declared}"),
                |field| {
                    let (name, ty) = field.split_once(": ").expect("name: type");
                    format!("{owner}.{name}: readonly {ty}")
                },
            );
            found.push(member);
        } else if let Some(name) = line.strip_prefix("export class ") {
            let name = name.strip_suffix(" {").expect("export class Name {");
            found.push(format!("class {name}"));
            class = Some(name);
        } else if let Some(alias) = declared.strip_prefix("export type ") {
            let name = alias.split_once(" = ").expect("type Name = …").0;
            if !GLUE_TYPES.contains(&name) {
                found.push(format!("type {alias}"));
            }
        } else if let Some(function) = declared.strip_prefix("export function ") {
            if !function.starts_with("initSync(") {
                found.push(format!("function {function}"));
                let name = function.split_once('(').expect("name(").0;
                found.extend(throws.map(|error| format!("{name} throws {error}")));
            }
        } else if line == "export interface InitOutput {" {
            glue = true;
        } else if !line.starts_with("export default function __wbg_init ") {
            panic!("the reader does not know {line:?}");
        }
        throws = None;
    }
    found.sort();
    found
}

#[test]
fn the_api_of_the_web_is_the_api_of_the_contract() {
    assert_eq!(from_dts(DTS), from_udl(UDL));
}

#[test]
fn from_udl_writes_each_declaration_of_the_contract_in_typescript() {
    let udl = r#"
        namespace n {
            [Throws=Failure] Thing open_thing(bytes raw_data, string? hint);
        };
        [Error] interface Failure { Broken(string why); TooNew(u32 found); };
        enum Kind { "Big", "SmallOne" };
        dictionary Info { string? web_site; sequence<string> some_ids; Kind kind; f64 x; };
        interface Thing { Info info_now(); };
    "#;
    assert_eq!(
        from_udl(udl),
        [
            "Failure.found: readonly number | undefined",
            "Failure.variant: readonly FailureVariant",
            "Failure.why: readonly string | undefined",
            "Info.kind: readonly Kind",
            "Info.someIds: readonly string[]",
            "Info.webSite: readonly string | undefined",
            "Info.x: readonly number",
            "Thing.infoNow(): Info",
            "class Failure",
            "class Info",
            "class Thing",
            "function openThing(rawData: Uint8Array | number[], hint: string | undefined): Thing",
            "openThing throws Failure",
            "type FailureVariant = \"Broken\" | \"TooNew\"",
            "type Kind = \"Big\" | \"SmallOne\"",
        ]
    );
}

#[test]
fn from_dts_reads_the_declarations_and_leaves_out_the_glue_of_wasm_bindgen() {
    let dts = r#"/* tslint:disable */
export type Kind = "Big" | "SmallOne";
/**
 * Doc.
 */
export class Info {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    readonly webSite: string | undefined;
    infoNow(): Info;
}
/**
 * @throws {Failure} Why.
 */
export function openThing(rawData: Uint8Array | number[]): Info;
export function version(): string;
export type InitInput = RequestInfo | URL;
export interface InitOutput {
    readonly memory: WebAssembly.Memory;
}
export type SyncInitInput = BufferSource | WebAssembly.Module;
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;
export default function __wbg_init (module_or_path?: InitInput): Promise<InitOutput>;
"#;
    assert_eq!(
        from_dts(dts),
        [
            "Info.infoNow(): Info",
            "Info.webSite: readonly string | undefined",
            "class Info",
            "function openThing(rawData: Uint8Array | number[]): Info",
            "function version(): string",
            "openThing throws Failure",
            "type Kind = \"Big\" | \"SmallOne\"",
        ]
    );
}

#[test]
fn a_web_api_that_strays_from_the_contract_breaks_the_parity() {
    let udl = from_udl(UDL);
    for (from, to) in [
        // A field gone, a field that is never missing, a renamed variant, a method gone, a
        // function that no longer throws.
        ("    readonly pois: number;\n", ""),
        (
            "readonly website: string | undefined;",
            "readonly website: string;",
        ),
        ("\"NorthAmerica\"", "\"Northamerica\""),
        ("    summary(): ResortSummary;\n", ""),
        (" * @throws {BundleError}", " * Throws"),
    ] {
        assert!(DTS.contains(from), "{from:?}");
        assert_ne!(from_dts(&DTS.replacen(from, to, 1)), udl, "{from:?}");
    }
}

#[test]
fn the_reader_refuses_a_declaration_it_does_not_know() {
    let read = std::panic::catch_unwind(|| from_dts("export const x = 1;\n"));
    assert!(read.is_err());
}

#[test]
fn from_udl_refuses_an_enum_whose_variants_have_fields() {
    // A union of names would drop `radius`: the parity has no mapping for it yet.
    let udl = "namespace n {}; [Enum] interface Shape { Circle(f64 radius); Square(); };";
    let read = std::panic::catch_unwind(|| from_udl(udl));
    let message = read.err().and_then(|panic| panic.downcast::<String>().ok());
    assert_eq!(
        message.as_deref().map(String::as_str),
        Some("the variant Shape::Circle has fields: map it")
    );
}

#[test]
fn camel_writes_names_as_uniffi_does() {
    for (name, expected) in [
        ("core_version", "coreVersion"),
        ("open_bundle", "openBundle"),
        ("unconnected_runs", "unconnectedRuns"),
        ("bbox", "bbox"),
    ] {
        assert_eq!(camel(name), expected);
    }
}
