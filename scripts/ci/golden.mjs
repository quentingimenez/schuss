// Golden fixtures (fixtures/golden/) never change once on main. Run by the repository tests
// (scripts/tests/golden.test.mjs), so by the repo checks and `cargo xtask verify`.
//
// The work is compared with the merge base of HEAD and origin/main, as the commit check and the
// mutation of the diff do; without origin/main, git fails and so does the check. Three views:
// - the tree of HEAD (`git ls-tree`, which no diff setting changes): each fixture of the base
//   keeps its mode and its content; the README keeps its mode, and may change to list a new
//   fixture; an added file is a plain file (mode 100644), is no `.gitattributes`, and has no twin
//   that differs only in case or Unicode form (one would overwrite the other on macOS and
//   Windows);
// - the attributes: every golden file stays `-text`, with no `filter`, `ident` or
//   `working-tree-encoding`, so no checkout on any platform rewrites its bytes;
// - the work tree: each fixture of the base reads, byte for byte, as its blob on the base, and
//   is not executable. That covers a change not committed yet, and what the checkout did to the
//   file.
// Only the final tree of the work counts: a commit that edits a fixture and a later one that
// puts it back leave nothing to refuse.

import { execFileSync } from 'node:child_process';
import { readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';

export const GOLDEN = 'fixtures/golden/';
export const README = `${GOLDEN}README.md`;
const PLAIN = '100644';
const ATTRIBUTES = {
  text: 'unset',
  filter: 'unspecified',
  ident: 'unspecified',
  'working-tree-encoding': 'unspecified',
};

// The environment of git without the variables that point it at another repository (as a git
// hook sets them), and without replace refs, which would change what ls-tree shows.
export function gitEnv(env = process.env) {
  const listed = execFileSync('git', ['rev-parse', '--local-env-vars'], { encoding: 'utf8' });
  const local = new Set(listed.split('\n'));
  const kept = Object.entries(env).filter(([name]) => !local.has(name));
  return { ...Object.fromEntries(kept), GIT_NO_REPLACE_OBJECTS: '1' };
}


// The entries of a `git ls-tree -r -z` output: [{ mode, type, object, path }].
export function entries(raw) {
  return raw
    .split('\0')
    .filter((line) => line !== '')
    .map((line) => {
      const tab = line.indexOf('\t');
      const [mode, type, object] = line.slice(0, tab).split(' ');
      return { mode, type, object, path: line.slice(tab + 1) };
    });
}

const fold = (path) => path.normalize('NFC').toLowerCase();

// The refused changes from the golden entries of the base to those of HEAD.
export function treeRefusals(base, head) {
  const before = new Set(base.map(({ path }) => path));
  const after = new Map(head.map((entry) => [entry.path, entry]));
  const refusals = [];
  for (const old of base) {
    const now = after.get(old.path);
    if (now === undefined) refusals.push(`${old.path}: deleted`);
    else if (now.mode !== old.mode) refusals.push(`${old.path}: mode ${old.mode} to ${now.mode}`);
    else if (now.object !== old.object && old.path !== README) refusals.push(`${old.path}: edited`);
  }
  const twins = new Map();
  for (const { path } of head) twins.set(fold(path), (twins.get(fold(path)) ?? 0) + 1);
  for (const { mode, path } of head.filter(({ path }) => !before.has(path))) {
    if (mode !== PLAIN) refusals.push(`${path}: added with mode ${mode}`);
    else if (path.endsWith('/.gitattributes')) refusals.push(`${path}: attributes in the folder`);
    else if (twins.get(fold(path)) > 1) refusals.push(`${path}: a twin in case or form`);
  }
  return refusals;
}

// The golden files whose attributes would let a checkout rewrite their bytes, from the output
// of `git check-attr -z`: path, attribute and value, each ended by NUL. Another output fails.
export function attributeRefusals(raw) {
  const fields = raw.split('\0').slice(0, -1);
  const refusals = [];
  for (let index = 0; index < fields.length; index += 3) {
    const [path, attribute, value] = fields.slice(index, index + 3);
    if (!Object.hasOwn(ATTRIBUTES, attribute)) {
      throw new Error(`unexpected output of git check-attr: ${JSON.stringify(raw)}`);
    }
    if (ATTRIBUTES[attribute] !== value) refusals.push(`${path}: ${attribute} is ${value}`);
  }
  return refusals;
}

// The fixtures of the base whose file in the work tree is not their blob, byte for byte, or is
// executable (they are all plain files on main).
export function workRefusals(root, base, blob) {
  const refusals = [];
  for (const { path, object } of base.filter(({ path }) => path !== README)) {
    let bytes;
    try {
      bytes = readFileSync(join(root, path));
    } catch {
      refusals.push(`${path}: missing from the work tree`);
      continue;
    }
    if (!bytes.equals(blob(object))) refusals.push(`${path}: the work tree differs from main`);
    if ((statSync(join(root, path)).mode & 0o111) !== 0) refusals.push(`${path}: executable`);
  }
  return refusals;
}

// Every refused change to the golden fixtures of the merge base of HEAD and origin/main.
export function goldenRefusals(root, env = gitEnv()) {
  // The output of git, as bytes; `text` reads it as UTF-8.
  const git = (args) => execFileSync('git', args, { cwd: root, env, maxBuffer: 1 << 28 });
  const text = (args) => git(args).toString();
  const base = text(['merge-base', 'HEAD', 'origin/main']).trim();
  const tree = (rev) => entries(text(['ls-tree', '-r', '-z', '--full-tree', rev, '--', GOLDEN]));
  const before = tree(base);
  const after = tree('HEAD');
  const paths = after.map(({ path }) => path);
  const names = Object.keys(ATTRIBUTES);
  const checkAttr = () => text(['check-attr', '-z', ...names, '--', ...paths]);
  // check-attr needs a path: without golden files, nothing to check.
  const attributes = paths.length === 0 ? [] : attributeRefusals(checkAttr());
  const blob = (object) => git(['cat-file', 'blob', object]);
  return [
    ...treeRefusals(before, after),
    ...attributes,
    ...workRefusals(root, before, blob),
  ];
}
