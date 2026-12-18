// The JavaScript glue that wasm-bindgen writes for the web (`--target web`), called as the web
// app calls it. `cargo xtask bindings` runs this file under Node once it has generated the wasm
// set: `node wasm/tests/glue.mjs <target>/bindings/wasm`. A failed test sets the exit code to 1.
// The name has no `.test.`: a bare `node --test` would run it without its directory.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";

const dir = process.argv[2];
if (dir === undefined) {
  throw new Error("usage: node wasm/tests/glue.mjs <directory of the generated wasm set>");
}
const glue = await import(pathToFileURL(join(dir, "schuss_wasm.js")).href);
glue.initSync({ module: readFileSync(join(dir, "schuss_wasm_bg.wasm")) });

/** The `version` of `[workspace.package]` in the root `Cargo.toml`. */
function workspaceVersion() {
  const manifest = readFileSync(new URL("../../Cargo.toml", import.meta.url), "utf8");
  const table = manifest.split("\n[").find((text) => text.startsWith("workspace.package]"));
  return table.match(/^version = "(.*)"$/m)[1];
}

test("coreVersion is the version of the workspace", () => {
  assert.equal(glue.coreVersion(), workspaceVersion());
});

/** The bytes of a file of fixtures/. */
function fixture(path) {
  return readFileSync(new URL(`../../fixtures/${path}`, import.meta.url));
}

/** `difficulty_convention` gives `difficultyConvention`, and `north_america` `NorthAmerica`. */
function camel(name, upper = false) {
  const words = name.split("_").map((word) => word[0].toUpperCase() + word.slice(1));
  return upper ? words.join("") : name.split("_")[0] + words.slice(1).join("");
}

test("the summary of Pralouvet 1850 is its expected summary, with the names of the API", () => {
  const resort = glue.openBundle(fixture("pralouvet-1850/bundle.json"));
  assert.ok(resort instanceof glue.Resort);
  const summary = resort.summary();
  assert.ok(summary instanceof glue.ResortSummary);
  const expected = JSON.parse(fixture("pralouvet-1850/expected/summary.json"));
  assert.equal(Object.keys(expected).length, 12);
  for (const [name, value] of Object.entries(expected)) {
    const read = summary[camel(name)];
    if (name === "difficulty_convention") {
      assert.equal(read, camel(value, true));
    } else if (name === "bbox") {
      assert.ok(read instanceof glue.BoundingBox);
      for (const corner of ["west", "south", "east", "north"]) {
        assert.equal(read[corner], value[corner], `bbox.${corner}`);
      }
    } else {
      // A null of the file is undefined in JavaScript.
      assert.equal(read, value ?? undefined, name);
    }
  }
});

/** The connectivity of `bytes`, checked to be a `Connectivity` whose lists are arrays. */
function connectivityOf(bytes) {
  const connectivity = glue.openBundle(bytes).connectivity();
  assert.ok(connectivity instanceof glue.Connectivity);
  for (const list of ["unconnectedRuns", "unconnectedLifts"]) {
    assert.ok(Array.isArray(connectivity[list]), list);
  }
  return connectivity;
}

test("the connectivity of Pralouvet 1850 is its expected one, with the names of the API", () => {
  const connectivity = connectivityOf(fixture("pralouvet-1850/bundle.json"));
  const expected = JSON.parse(fixture("pralouvet-1850/expected/connectivity.json"));
  assert.equal(Object.keys(expected).length, 7);
  for (const [name, value] of Object.entries(expected)) {
    assert.deepEqual(connectivity[camel(name)], value, name);
  }
});

test("an empty resort of the corpus connects nothing and has no area", () => {
  const { text } = fixture("minimal/corpus.jsonl")
    .toString("utf8")
    .split("\n")
    .filter((line) => line !== "")
    .map((line) => JSON.parse(line))
    .find((testCase) => testCase.name === "an empty resort");
  const connectivity = connectivityOf(Buffer.from(text, "utf8"));
  for (const name of ["runs", "connectedRuns", "lifts", "connectedLifts", "areas"]) {
    assert.equal(connectivity[name], 0, name);
  }
  assert.deepEqual(connectivity.unconnectedRuns, []);
  assert.deepEqual(connectivity.unconnectedLifts, []);
});

test("each case of the corpus is read, or throws a BundleError with its variant and field", () => {
  const variants = new Set();
  for (const line of fixture("minimal/corpus.jsonl").toString("utf8").split("\n")) {
    if (line === "") continue;
    const { name, expected, text, base64 } = JSON.parse(line);
    const bytes = text === undefined ? Buffer.from(base64, "base64") : Buffer.from(text, "utf8");
    if (expected.ok) {
      assert.ok(glue.openBundle(bytes) instanceof glue.Resort, name);
      continue;
    }
    assert.throws(
      () => glue.openBundle(bytes),
      (error) => {
        assert.ok(error instanceof glue.BundleError, `${name}: ${error}`);
        assert.equal(error.variant, expected.error, name);
        assert.equal(error.found, expected.found, name);
        const reason = expected.error === "UnsupportedVersion" ? "undefined" : "string";
        assert.equal(typeof error.reason, reason, name);
        assert.notEqual(error.reason, "", name);
        variants.add(error.variant);
        return true;
      },
    );
  }
  assert.deepEqual([...variants].sort(), ["Inconsistent", "Malformed", "UnsupportedVersion"]);
});
