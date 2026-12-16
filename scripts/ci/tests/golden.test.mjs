// Guards scripts/ci/golden.mjs on real git repositories: a golden fixture already on main can be
// neither edited, deleted, renamed, changed in mode nor rewritten by its attributes, committed or
// not; a plain file can be added.
import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { devNull, tmpdir } from 'node:os';
import { join } from 'node:path';

// git here reads no config of the machine (signing, hooks, attributes files) and no variable of
// a calling git (a hook sets GIT_DIR): these tests check the module, not the machine.
for (const name of Object.keys(process.env)) {
  if (name.startsWith('GIT_')) delete process.env[name];
}
process.env.GIT_CONFIG_GLOBAL = devNull;
process.env.GIT_CONFIG_NOSYSTEM = '1';

const { attributeRefusals, entries, gitEnv, goldenRefusals, treeRefusals } = await import('../golden.mjs');

const API = 'fixtures/golden/api-v1.sha256';
const README = 'fixtures/golden/README.md';
const ATTRIBUTES = '.gitattributes';

// A repository whose main holds a golden fixture, its README and the attributes of this
// repository, with origin/main on it and a work branch checked out; `work(git, write)` changes
// it. Returns the refusals of the module.
function repository(work, check = (root) => goldenRefusals(root)) {
  const root = mkdtempSync(join(tmpdir(), 'golden-'));
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' });
  const write = (path, text) => writeFileSync(join(root, path), text);
  try {
    git('init', '-q', '-b', 'main');
    git('config', 'user.email', 'test@example.com');
    git('config', 'user.name', 'test');
    mkdirSync(join(root, 'fixtures/golden'), { recursive: true });
    mkdirSync(join(root, 'contracts'));
    write(ATTRIBUTES, '* text=auto eol=lf\nfixtures/** -text\n');
    write(API, 'abc\n');
    write(README, '# Golden\n');
    write('contracts/schuss.udl', 'interface Resort {};\n');
    git('add', '.');
    git('commit', '-q', '-m', 'main');
    git('update-ref', 'refs/remotes/origin/main', 'HEAD');
    git('switch', '-q', '-c', 'work');
    work(git, write, root);
    return check(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

const commit = (git) => git('commit', '-q', '-am', 'work');
// Writes the file again from the index, as a fresh checkout does.
const checkout = (git, root, path) => {
  rmSync(join(root, path));
  git('checkout', '--', path);
};

test('a work that adds a plain golden file, or edits the README or another file, passes', () => {
  assert.deepEqual(repository(() => {}), []);
  const added = repository((git, write) => {
    write('fixtures/golden/api-v2.sha256', 'def\n');
    write(README, '# Golden\n- api-v2\n');
    write('contracts/schuss.udl', 'interface Resort { void x(); };\n');
    git('add', '.');
    commit(git);
    write('fixtures/golden/bundle-v1.json', '{}\n');
    git('add', 'fixtures/golden/bundle-v1.json');
    write(README, '# Golden\n- api-v2\n- bundle-v1\n');
  });
  assert.deepEqual(added, []);
});

test('an edit of a golden file is refused, committed or not', () => {
  assert.deepEqual(
    repository((git, write) => {
      write(API, 'abd\n');
      commit(git);
    }),
    [`${API}: edited`, `${API}: the work tree differs from main`],
  );
  assert.deepEqual(
    repository((git, write) => write(API, 'abd\n')),
    [`${API}: the work tree differs from main`],
  );
});

test('a committed edit is refused even when the work tree shows the old file', () => {
  assert.deepEqual(
    repository((git, write) => {
      write(API, 'abd\n');
      commit(git);
      write(API, 'abc\n');
    }),
    [`${API}: edited`],
  );
});

test('a deletion, a rename, or a change of mode of a golden file or of the README is refused', () => {
  assert.deepEqual(
    repository((git) => {
      git('rm', '-q', API);
      commit(git);
    }),
    [`${API}: deleted`, `${API}: missing from the work tree`],
  );
  assert.deepEqual(
    repository((git, write, root) => rmSync(join(root, API))),
    [`${API}: missing from the work tree`],
  );
  assert.deepEqual(
    repository((git) => {
      git('mv', API, 'fixtures/golden/api-v1.txt');
      commit(git);
    }),
    [`${API}: deleted`, `${API}: missing from the work tree`],
  );
  for (const path of [API, README]) {
    assert.deepEqual(
      repository((git) => {
        git('update-index', '--chmod=+x', path);
        git('commit', '-q', '-m', 'mode');
      }),
      [`${path}: mode 100644 to 100755`],
    );
  }
  assert.deepEqual(
    repository((git) => {
      git('rm', '-q', README);
      commit(git);
    }),
    [`${README}: deleted`],
  );
  assert.deepEqual(
    repository((git, write, root) => chmodSync(join(root, API), 0o744)),
    [`${API}: executable`],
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
    assert.deepEqual(repository(add(mode, path)), [`${path}: added with mode ${mode}`], mode);
  }
});

test('an added golden file that differs from another only in case or Unicode form is refused', () => {
  const add = (path) => (git) => {
    const blob = git('hash-object', '-w', '--stdin', '--path', API).trim();
    git('update-index', '--add', '--cacheinfo', `100644,${blob},${path}`);
    git('commit', '-q', '-m', 'add');
  };
  const upper = 'fixtures/golden/API-V1.sha256';
  assert.deepEqual(repository(add(upper)), [`${upper}: a twin in case or form`]);
  const composed = 'fixtures/golden/café.json';
  const decomposed = 'fixtures/golden/café.json';
  assert.deepEqual(
    repository((git) => {
      add(composed)(git);
      add(decomposed)(git);
    }),
    [`${decomposed}: a twin in case or form`, `${composed}: a twin in case or form`].sort(),
  );
});

test('attributes that rewrite a golden file at checkout are refused, in the folder or above', () => {
  assert.deepEqual(
    repository((git, write, root) => {
      write('fixtures/golden/.gitattributes', 'api-v1.sha256 text eol=crlf\n');
      git('add', '.');
      commit(git);
      checkout(git, root, API);
    }),
    [
      'fixtures/golden/.gitattributes: attributes in the folder',
      `${API}: text is set`,
      `${API}: the work tree differs from main`,
    ],
  );
  assert.deepEqual(
    repository((git, write, root) => {
      write(ATTRIBUTES, '* text=auto eol=lf\nfixtures/** text eol=crlf\n');
      commit(git);
      checkout(git, root, API);
    }),
    [`${README}: text is set`, `${API}: text is set`, `${API}: the work tree differs from main`],
  );
  assert.deepEqual(
    repository((git, write) => {
      const pinned = 'fixtures/** -text ident filter=x working-tree-encoding=ISO-8859-1';
      write(ATTRIBUTES, `* text=auto eol=lf\n${pinned}\n`);
      commit(git);
    }),
    [README, API].flatMap((path) => [
      `${path}: filter is x`,
      `${path}: ident is set`,
      `${path}: working-tree-encoding is ISO-8859-1`,
    ]),
  );
});

test('without origin/main the check fails', () => {
  assert.throws(
    () => repository((git) => git('update-ref', '-d', 'refs/remotes/origin/main')),
    /merge-base HEAD origin\/main/,
  );
});

test('the check reads the repository it is given, whatever GIT_DIR a calling git sets', () => {
  const edited = (git, write) => {
    write(API, 'abd\n');
    commit(git);
  };
  const other = mkdtempSync(join(tmpdir(), 'golden-other-'));
  // As a git hook sets them, around the check only.
  const called = (root) => {
    process.env.GIT_DIR = join(other, '.git');
    process.env.GIT_INDEX_FILE = join(other, '.git', 'index');
    try {
      return { refusals: goldenRefusals(root), env: gitEnv() };
    } finally {
      delete process.env.GIT_DIR;
      delete process.env.GIT_INDEX_FILE;
    }
  };
  try {
    execFileSync('git', ['init', '-q', other]);
    const { refusals, env } = repository(edited, called);
    assert.deepEqual(refusals, [`${API}: edited`, `${API}: the work tree differs from main`]);
    assert.equal(env.GIT_DIR, undefined);
    assert.equal(env.GIT_INDEX_FILE, undefined);
    assert.equal(env.GIT_NO_REPLACE_OBJECTS, '1');
    assert.equal(gitEnv({ HOME: '/home/x' }).HOME, '/home/x');
  } finally {
    rmSync(other, { recursive: true, force: true });
  }
});

test('the output of git ls-tree is read entry by entry, a tab in a path included', () => {
  const raw = [
    '100644 blob 1111111\tfixtures/golden/a\tb',
    '120000 blob 3333333\tfixtures/golden/c',
    '',
  ].join('\0');
  assert.deepEqual(entries(raw), [
    { mode: '100644', type: 'blob', object: '1111111', path: 'fixtures/golden/a\tb' },
    { mode: '120000', type: 'blob', object: '3333333', path: 'fixtures/golden/c' },
  ]);
  assert.deepEqual(entries(''), []);
});

test('the output of git check-attr is read three fields at a time', () => {
  const raw = ['a', 'text', 'unset', 'a', 'filter', 'unspecified', 'b', 'text', 'set', ''].join('\0');
  assert.deepEqual(attributeRefusals(raw), ['b: text is set']);
  assert.deepEqual(attributeRefusals(''), []);
  for (const odd of ['a\0eol\0lf\0', 'a\0text\0unset\0b\0', 'a\0toString\0x\0']) {
    assert.throws(() => attributeRefusals(odd), /unexpected output of git check-attr/, odd);
  }
});

test('a repository with no golden fixture passes', () => {
  const none = repository((git) => {
    git('rm', '-q', '-r', 'fixtures/golden');
    commit(git);
    git('update-ref', 'refs/remotes/origin/main', 'HEAD');
  });
  assert.deepEqual(none, []);
});

test('only the refused changes of the tree are kept', () => {
  const entry = (path, mode = '100644', object = 'o1') => ({ mode, type: 'blob', object, path });
  const base = [entry(README), entry(API), entry('fixtures/golden/b.json', '100644', 'o2')];
  assert.deepEqual(treeRefusals(base, base), []);
  // Case-insensitive file systems fold simple cases: ß and ss stay two files.
  const sharp = [...base, entry('fixtures/golden/stra\u00dfe.json')];
  assert.deepEqual(treeRefusals(sharp, [...sharp, entry('fixtures/golden/strasse.json')]), []);
  assert.deepEqual(
    treeRefusals(base, [
      entry(README, '100644', 'o9'),
      entry(API, '100644', 'o9'),
      entry('fixtures/golden/new.json'),
      entry('fixtures/golden/sub/.gitattributes'),
    ]),
    [
      `${API}: edited`,
      'fixtures/golden/b.json: deleted',
      'fixtures/golden/sub/.gitattributes: attributes in the folder',
    ],
  );
});
