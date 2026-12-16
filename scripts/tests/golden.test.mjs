// The golden fixtures (fixtures/golden/) never change once on main: a pull request may add one,
// never edit, delete or rename one. Their README, which lists them, may change.

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));
const GOLDEN = 'fixtures/golden/';
const README = `${GOLDEN}README.md`;

const git = (...args) => execFileSync('git', args, { cwd: ROOT, encoding: 'utf8' });

// The golden fixtures that a `git diff --name-status --no-renames -z` output changes other than
// by adding them: [{ status, path }].
function edits(output) {
  const fields = output.split('\0').filter((field) => field !== '');
  const entries = [];
  for (let index = 0; index < fields.length; index += 2) {
    entries.push({ status: fields[index], path: fields[index + 1] });
  }
  const golden = ({ path }) => path.startsWith(GOLDEN) && path !== README;
  return entries.filter((entry) => golden(entry) && entry.status !== 'A');
}

test('the work only adds golden fixtures to those of main', () => {
  // The merge base, as the commit check and the mutation of the diff take it; the work tree,
  // so that uncommitted changes count too. Without origin/main, git fails and so does the test.
  const base = git('merge-base', 'HEAD', 'origin/main').trim();
  const output = git('diff', '--name-status', '--no-renames', '-z', base, '--', GOLDEN);
  assert.deepEqual(edits(output), [], 'a golden fixture changed: add a new version instead');
});

test('an edit, a deletion or a change of type is refused; an addition or the README is not', () => {
  const diff = (...entries) => entries.map(([status, path]) => `${status}\0${path}\0`).join('');
  assert.deepEqual(edits(''), []);
  assert.deepEqual(
    edits(diff(['A', `${GOLDEN}api-v2.sha256`], ['M', README], ['M', 'contracts/schuss.udl'])),
    [],
  );
  assert.deepEqual(
    edits(
      diff(
        ['M', `${GOLDEN}api-v1.sha256`],
        ['D', `${GOLDEN}bundle-v1.json`],
        ['T', `${GOLDEN}api-v2.sha256`],
        ['A', `${GOLDEN}api-v3.sha256`],
      ),
    ),
    [
      { status: 'M', path: `${GOLDEN}api-v1.sha256` },
      { status: 'D', path: `${GOLDEN}bundle-v1.json` },
      { status: 'T', path: `${GOLDEN}api-v2.sha256` },
    ],
  );
  // A golden file named like the README, deeper in the folder, is still golden.
  assert.deepEqual(edits(diff(['M', `${GOLDEN}api/README.md`])), [
    { status: 'M', path: `${GOLDEN}api/README.md` },
  ]);
});
