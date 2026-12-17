/* tslint:disable */
/* eslint-disable */
/**
 * Which error a `BundleError` is. The apps show the text `bundle.error.<variant in
 * snake_case>` of strings/fr.json.
 */

export type BundleErrorVariant = "Malformed" | "UnsupportedVersion" | "Inconsistent";
/**
 * How the resort's country shows run difficulty.
 */

export type DifficultyConvention = "Europe" | "NorthAmerica" | "Japan";

/**
 * West, south, east and north, in degrees; it never crosses the antimeridian.
 */
export class BoundingBox {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Degrees of longitude.
     */
    readonly east: number;
    /**
     * Degrees of latitude.
     */
    readonly north: number;
    /**
     * Degrees of latitude.
     */
    readonly south: number;
    /**
     * Degrees of longitude.
     */
    readonly west: number;
}

/**
 * Why a bundle could not be read: `BundleError` of the UDL.
 */
export class BundleError {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The `format_version` of the bundle: set for `UnsupportedVersion`.
     */
    readonly found: number | undefined;
    /**
     * For the logs, in English: set for `Malformed` and `Inconsistent`.
     */
    readonly reason: string | undefined;
    /**
     * Which error it is.
     */
    readonly variant: BundleErrorVariant;
}

/**
 * Which runs and lifts a skier can take and come back from (`docs/specs/connexite.md`).
 */
export class Connectivity {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The parts of the graph where a skier can go round with a lift.
     */
    readonly areas: number;
    /**
     * The lifts that are connected.
     */
    readonly connectedLifts: number;
    /**
     * The runs that are connected.
     */
    readonly connectedRuns: number;
    /**
     * The lifts of the graph.
     */
    readonly lifts: number;
    /**
     * The runs of the graph: downhill runs and connections.
     */
    readonly runs: number;
    /**
     * Ids of the lifts that are not connected, sorted by their UTF-8 bytes.
     */
    readonly unconnectedLifts: string[];
    /**
     * Ids of the runs that are not connected, sorted by their UTF-8 bytes.
     */
    readonly unconnectedRuns: string[];
}

/**
 * A bundle the core has read and checked.
 */
export class Resort {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The connectivity of the resort.
     *
     * # Panics
     *
     * Always, until the core computes the connectivity (its task of wave 1).
     */
    connectivity(): Connectivity;
    /**
     * The summary of the resort.
     */
    summary(): ResortSummary;
}

/**
 * The resort as the bundle describes it, with what the apps need before showing its map.
 */
export class ResortSummary {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The credit line to show on the map, as is.
     */
    readonly attribution: string;
    /**
     * Where the resort is.
     */
    readonly bbox: BoundingBox;
    /**
     * ISO 3166-1 alpha-2.
     */
    readonly country: string;
    /**
     * How the country shows run difficulty.
     */
    readonly difficultyConvention: DifficultyConvention;
    /**
     * The number to call for help, as dialled.
     */
    readonly emergencyNumber: string;
    /**
     * The id of the resort.
     */
    readonly id: string;
    /**
     * Every lift.
     */
    readonly lifts: number;
    /**
     * Its name, shown as is.
     */
    readonly name: string;
    /**
     * Every place.
     */
    readonly pois: number;
    /**
     * Every run, whatever its kind.
     */
    readonly runs: number;
    /**
     * IANA time zone.
     */
    readonly timezone: string;
    /**
     * http or https, with a domain name; `undefined` when unknown.
     */
    readonly website: string | undefined;
}

/**
 * The version of the core library (its `Cargo.toml`).
 */
export function coreVersion(): string;

/**
 * Reads a resort bundle from the bytes of its JSON file, as the core does.
 *
 * @throws {BundleError} Why the bundle could not be read.
 *
 * # Errors
 *
 * Why the bundle could not be read.
 */
export function openBundle(data: Uint8Array | number[]): Resort;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_boundingbox_free: (a: number, b: number) => void;
    readonly __wbg_bundleerror_free: (a: number, b: number) => void;
    readonly __wbg_connectivity_free: (a: number, b: number) => void;
    readonly __wbg_get_boundingbox_east: (a: number) => number;
    readonly __wbg_get_boundingbox_north: (a: number) => number;
    readonly __wbg_get_boundingbox_south: (a: number) => number;
    readonly __wbg_get_boundingbox_west: (a: number) => number;
    readonly __wbg_get_connectivity_areas: (a: number) => number;
    readonly __wbg_get_connectivity_connectedLifts: (a: number) => number;
    readonly __wbg_get_connectivity_connectedRuns: (a: number) => number;
    readonly __wbg_get_connectivity_lifts: (a: number) => number;
    readonly __wbg_get_connectivity_runs: (a: number) => number;
    readonly __wbg_get_connectivity_unconnectedLifts: (a: number) => [number, number];
    readonly __wbg_get_connectivity_unconnectedRuns: (a: number) => [number, number];
    readonly __wbg_get_resortsummary_attribution: (a: number) => [number, number];
    readonly __wbg_get_resortsummary_bbox: (a: number) => number;
    readonly __wbg_get_resortsummary_country: (a: number) => [number, number];
    readonly __wbg_get_resortsummary_difficultyConvention: (a: number) => number;
    readonly __wbg_get_resortsummary_emergencyNumber: (a: number) => [number, number];
    readonly __wbg_get_resortsummary_id: (a: number) => [number, number];
    readonly __wbg_get_resortsummary_lifts: (a: number) => number;
    readonly __wbg_get_resortsummary_name: (a: number) => [number, number];
    readonly __wbg_get_resortsummary_pois: (a: number) => number;
    readonly __wbg_get_resortsummary_runs: (a: number) => number;
    readonly __wbg_get_resortsummary_timezone: (a: number) => [number, number];
    readonly __wbg_get_resortsummary_website: (a: number) => [number, number];
    readonly __wbg_resort_free: (a: number, b: number) => void;
    readonly __wbg_resortsummary_free: (a: number, b: number) => void;
    readonly bundleerror_found: (a: number) => number;
    readonly bundleerror_reason: (a: number) => [number, number];
    readonly bundleerror_variant: (a: number) => number;
    readonly coreVersion: () => [number, number];
    readonly openBundle: (a: number, b: number) => [number, number, number];
    readonly resort_connectivity: (a: number) => number;
    readonly resort_summary: (a: number) => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __externref_drop_slice: (a: number, b: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
