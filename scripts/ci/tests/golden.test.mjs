// Guards scripts/ci/golden.mjs on real git repositories: a golden fixture already on main can be
// neither edited, deleted, renamed nor changed in mode, committed or not; one can be added.
import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { entries, goldenChanges, refused } from '../golden.mjs';

const API = 'fixtures/golden/api-v1.sha256';
const README = 'fixtures/golden/README.md';

// A repository whose main holds a golden fixture and its README, with origin/main on it and a
// work branch checked out. `work(git, write)` then changes it.
function repository(work) {
  const root = mkdtempSync(join(tmpdir(), 'golden-'));
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' });
  const write = (path, text) => writeFileSync(join(root, path), text);
  try {
    git('init', '-q', '-b', 'main');
    git('config', 'user.email', 'test@example.com');
    git('config', 'user.name', 'test');
    git('config', 'core.autocrlf', 'false');
    mkdirSync(join(root, 'fixtures/golden'), { recursive: true });
    mkdirSync(join(root, 'contracts'));
    write(API, 'abc\n');
    write(README, '# Golden\n');
    write('contracts/schuss.udl', 'interface Resort {};\n');
    git('add', '.');
    git('commit', '-q', '-m', 'main');
    git('update-ref', 'refs/remotes/origin/main', 'HEAD');
    git('switch', '-q', '-c', 'work');
    work(git, write);
    return goldenChanges(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

const commit = (git) => git('commit', '-q', '-am', 'work');
const none = { tree: [], work: [] };

test('a work that adds a plain golden file, or edits the README or another file, passes', () => {
  assert.deepEqual(repository(() => {}), none);
  const added = repository((git, write) => {
    write('fixtures/golden/api-v2.sha256', 'def\n');
    write(README, '# Golden\n- api-v2\n');
    write('contracts/schuss.udl', 'interface Resort { void x(); };\n');
    git('add', '.');
    commit(git);
    write('fixtures/golden/bundle-v1.json', '{}\n');
    git('add', 'fixtures/golden/bundle-v1.json');
  });
  assert.deepEqual(added, none);
});

test('an edit of a golden file is refused, committed or not', () => {
  const edit = { mode: '100644', status: 'M', path: API };
  assert.deepEqual(
    repository((git, write) => {
      write(API, 'abd\n');
      commit(git);
    }),
    { tree: [edit], work: [edit] },
  );
  assert.deepEqual(
    repository((git, write) => write(API, 'abd\n')),
    { tree: [], work: [edit] },
  );
});

test('a committed edit is refused even when the work tree shows the old file', () => {
  // As a change of .gitattributes can hide it (a committed CRLF file read back as LF).
  const edit = { mode: '100644', status: 'M', path: API };
  assert.deepEqual(
    repository((git, write) => {
      write(API, 'abd\n');
      commit(git);
      write(API, 'abc\n');
    }),
    { tree: [edit], work: [] },
  );
});

test('a deletion, a rename or a change of mode of a golden file, or a deleted README, is refused', () => {
  const deleted = { mode: '000000', status: 'D', path: API };
  assert.deepEqual(
    repository((git) => {
      git('rm', '-q', API);
      commit(git);
    }).tree,
    [deleted],
  );
  assert.deepEqual(
    repository((git) => {
      git('mv', API, 'fixtures/golden/api-v1.txt');
      commit(git);
    }).tree,
    [deleted],
  );
  assert.deepEqual(
    repository((git) => {
      git('update-index', '--chmod=+x', API);
      git('commit', '-q', '-m', 'mode');
    }).tree,
    [{ mode: '100755', status: 'M', path: API }],
  );
  assert.deepEqual(
    repository((git) => {
      git('rm', '-q', README);
      commit(git);
    }).tree,
    [{ mode: '000000', status: 'D', path: README }],
  );
});

test('a golden file added as a link, an executable or a submodule is refused', () => {
  const add = (mode, path) => (git) => {
    const blob = git('hash-object', '-w', '--stdin', '--path', API).trim();
    const object = mode === '160000' ? git('rev-parse', 'HEAD').trim() : blob;
    git('update-index', '--add', '--cacheinfo', `${mode},${object},${path}`);
    git('commit', '-q', '-m', 'add');
  };
  for (const mode of ['120000', '100755', '160000']) {
    const path = `fixtures/golden/api-v2-${mode}`;
    assert.deepEqual(repository(add(mode, path)).tree, [{ mode, status: 'A', path }], mode);
  }
});

test('without origin/main the check fails', () => {
  assert.throws(() => repository((git) => git('update-ref', '-d', 'refs/remotes/origin/main')));
});

test('the raw output of git diff is read entry by entry', () => {
  const raw = [
    ':100644 100644 1111111 2222222 M',
    'fixtures/golden/a b',
    ':000000 120000 0000000 3333333 A',
    'fixtures/golden/c',
    '',
  ].join('\0');
  assert.deepEqual(entries(raw), [
    { mode: '100644', status: 'M', path: 'fixtures/golden/a b' },
    { mode: '120000', status: 'A', path: 'fixtures/golden/c' },
  ]);
  assert.deepEqual(entries(''), []);
});

test('only refused changes to golden paths are kept', () => {
  const entry = (mode, status, path) => ({ mode, status, path });
  assert.deepEqual(
    refused([
      entry('100644', 'A', 'fixtures/golden/api-v2.sha256'),
      entry('100644', 'M', README),
      entry('100644', 'M', 'contracts/schuss.udl'),
      entry('000000', 'D', 'contracts/old.udl'),
      entry('100644', 'M', 'fixtures/golden/api/README.md'),
      entry('100644', 'T', API),
      entry('100755', 'A', 'fixtures/golden/run'),
    ]),
    [
      entry('100644', 'M', 'fixtures/golden/api/README.md'),
      entry('100644', 'T', API),
      entry('100755', 'A', 'fixtures/golden/run'),
    ],
  );
});
