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

test("openBundle throws a BundleError, Malformed, until the core reads bundles", () => {
  for (const bundle of [new Uint8Array(), new TextEncoder().encode("{}")]) {
    assert.throws(
      () => glue.openBundle(bundle),
      (error) => {
        assert.ok(error instanceof glue.BundleError, String(error));
        assert.equal(error.variant, "Malformed");
        assert.equal(error.reason, "the core cannot read bundles yet");
        assert.equal(error.found, undefined);
        return true;
      },
    );
  }
});
