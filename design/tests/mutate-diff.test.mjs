// The mutation of the lines of design/ that a branch changes (mutate-diff.mjs, which npm runs as
// `test:mutation`): the files and the lines that Stryker gets, what the last line says, which
// `cargo xtask verify` reads, and when the run fails. The stand-in of Stryker is a shell script
// and the repositories are made with git: these tests run under Linux, in Coder and in the CI.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, globSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { devNull, tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { REPORT, count, main, mutable, parseDiff, upstream } from '../mutate-diff.mjs';
import STRYKER from '../stryker.config.mjs';

const DESIGN = fileURLToPath(new URL('..', import.meta.url));
const SCRIPT = join(DESIGN, 'mutate-diff.mjs');

// The environment of the children: no variable of a calling git, no config of the machine, and no
// base of a PR of the CI. Under Stryker it carries the active mutant to the script that a child runs.
const ENV = {
  ...Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('GIT_') && name !== 'GITHUB_BASE_REF')),
  GIT_CONFIG_GLOBAL: devNull,
  GIT_CONFIG_NOSYSTEM: '1',
};

const scratch = () => mkdtempSync(join(tmpdir(), 'schuss-design-'));

// A `stryker` at the head of the PATH of this process, which notes that it ran and fails at once
// with a code of its own. main runs the `stryker` of the environment it is given, never this one:
// under Stryker, the PATH of this process holds the real one, which would run the tests again.
const WITNESS = scratch();
writeFileSync(join(WITNESS, 'stryker'), `#!/bin/sh\necho ran >> '${WITNESS}/ran'\nexit 97\n`);
chmodSync(join(WITNESS, 'stryker'), 0o755);
process.env.PATH = `${WITNESS}:${process.env.PATH}`;

// Writes `files` (path → text) under `root`.
function write(root, files) {
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
}

// A directory with a `stryker` that notes its arguments (their count, then one a line) and its
// directory, says STRYKER_SAYS, then does what STRYKER_DOES says: write the report of
// STRYKER_REPORT and pass, pass without a report, fail with 3, or stop on a signal.
function standIn() {
  const dir = scratch();
  const script = `#!/bin/sh
{ printf '%s\\n' "$#"; printf '%s\\n' "$@"; } >> '${dir}/calls'
pwd -P >> '${dir}/cwd'
[ -n "$STRYKER_SAYS" ] && echo "$STRYKER_SAYS"
case "$STRYKER_DOES" in
  pass) mkdir -p '${dirname(REPORT)}' && cp "$STRYKER_REPORT" '${REPORT}' ;;
  fail) exit 3 ;;
  stop) kill -TERM $$ ;;
esac
`;
  writeFileSync(join(dir, 'stryker'), script);
  chmodSync(join(dir, 'stryker'), 0o755);
  return dir;
}

// The lines that the stand-in of `bin` noted in `what`, or null when it never ran.
function noted(bin, what) {
  try {
    return readFileSync(join(bin, what), 'utf8').split('\n').slice(0, -1);
  } catch {
    return null;
  }
}

// What the one run of the stand-in of `bin` mutated: the entries of `run --mutate <entries>`,
// sorted, since their order tells Stryker nothing.
function mutated(bin) {
  const [words, run, flag, entries, ...rest] = noted(bin, 'calls') ?? [];
  assert.deepEqual([words, run, flag, rest], ['3', 'run', '--mutate', []], 'stryker runs once, as `run --mutate <entries>`');
  return entries.split(',').sort();
}

// A report of Stryker: the mutants of each file, with their status.
const report = (...statuses) => ({
  files: {
    'color.mjs': { mutants: statuses.slice(0, 2).map((status) => ({ status })) },
    'marks.mjs': { mutants: statuses.slice(2).map((status) => ({ status })) },
  },
});

// The path of a report of three mutants, one of them disabled by a comment.
function fixture() {
  const path = join(scratch(), 'report.json');
  writeFileSync(path, JSON.stringify(report('Killed', 'Ignored', 'Timeout')));
  return path;
}

test('Stryker mutates the modules at the root of the lane, and nothing else', () => {
  for (const file of ['color.mjs', 'gate.mjs', 'build.mjs', 'marks.mjs', 'mutate-diff.mjs', 'my file.mjs']) {
    assert.equal(mutable(file), true, file);
  }
  for (const file of [
    'stryker.config.mjs',
    'tests/color.test.mjs',
    'tests/expected.mjs',
    'dist/tokens.mjs',
    'pictograms/draw.mjs',
    'tokens.json',
    'package.json',
    'review.html',
    'color.js',
    'color.mjs.orig',
    'mjs',
  ]) {
    assert.equal(mutable(file), false, file);
  }
});

// Every file of the lane, from design/, but what npm and Stryker write there.
function files(dir = '') {
  return readdirSync(join(DESIGN, dir), { withFileTypes: true })
    .filter((entry) => !['node_modules', '.stryker-tmp', 'reports'].includes(entry.name))
    .flatMap((entry) => (entry.isDirectory() ? files(`${dir}${entry.name}/`) : [`${dir}${entry.name}`]));
}

test('the diff mutates the files that the full mutation of stryker.config.mjs mutates', () => {
  const matching = (patterns) => patterns.flatMap((pattern) => globSync(pattern, { cwd: DESIGN }));
  const left = matching(STRYKER.mutate.filter((pattern) => pattern.startsWith('!')).map((pattern) => pattern.slice(1)));
  const full = matching(STRYKER.mutate.filter((pattern) => !pattern.startsWith('!'))).filter((file) => !left.includes(file));
  assert.ok(full.includes('color.mjs') && full.includes('mutate-diff.mjs'), `the full mutation mutates ${full}`);
  assert.deepEqual(files().filter(mutable).sort(), full.sort());
});

// `git diff -U0 --relative --no-prefix` from design/.
const DIFF = [
  'diff --git color.mjs color.mjs',
  'index 1111111..2222222 100644',
  '--- color.mjs',
  '+++ color.mjs',
  // Two lines added after the third: the first and the last line of the block.
  '@@ -3,0 +4,2 @@ export function contrastRatio',
  '+const a = 1;',
  // An added line that reads like a header: `++ b`.
  '+++ b',
  '@@ -10 +12 @@ function parsed',
  '-  return {};',
  '+  return null;',
  // Lines removed, none added: nothing to mutate.
  '@@ -20,2 +21,0 @@',
  '-gone',
  '-gone too',
  // A removed line, then an added one that reads like a header.
  '@@ -25 +23 @@',
  '-x = 1;',
  '+++ x',
  // Ten lines and more: two digits in the header.
  '@@ -30,0 +31,12 @@',
  ...Array.from({ length: 12 }, (_, line) => `+line ${String(line)}`),
  // The last line of a file that ends without a line break.
  '@@ -50 +50 @@',
  '-last',
  '\\ No newline at end of file',
  '+the last',
  '\\ No newline at end of file',
  'diff --git tests/color.test.mjs tests/color.test.mjs',
  '--- tests/color.test.mjs',
  '+++ tests/color.test.mjs',
  '@@ -1 +1 @@',
  '-a',
  '+b',
  'diff --git stryker.config.mjs stryker.config.mjs',
  '--- stryker.config.mjs',
  '+++ stryker.config.mjs',
  '@@ -1 +1 @@',
  '-a',
  '+b',
  // A new file: git ends a path that holds a space with a tab.
  'diff --git my file.mjs my file.mjs',
  'new file mode 100644',
  '--- /dev/null',
  '+++ my file.mjs\t',
  '@@ -0,0 +1 @@',
  '+export const b = 2;',
  // git writes a path with a quote or a backslash as a C string.
  'diff --git "a\\"b.mjs" "a\\"b.mjs"',
  '--- "a\\"b.mjs"',
  '+++ "a\\"b.mjs"',
  '@@ -2 +2 @@',
  '-a',
  '+b',
  'diff --git gate.mjs gate.mjs',
  'deleted file mode 100644',
  '--- gate.mjs',
  '+++ /dev/null',
  '@@ -1,3 +0,0 @@',
  '-one',
  '-two',
  '-three',
  '',
].join('\n');

// The entries of DIFF, as Stryker reads them.
const RANGES = ['color.mjs:4-5', 'color.mjs:12-12', 'color.mjs:23-23', 'color.mjs:31-42', 'color.mjs:50-50', 'my file.mjs:1-1', 'a"b.mjs:2-2'];

test('parseDiff gives the first and the last new line of each hunk of the files that Stryker mutates', () => {
  assert.deepEqual(parseDiff(DIFF), [
    { file: 'color.mjs', start: 4, end: 5 },
    { file: 'color.mjs', start: 12, end: 12 },
    { file: 'color.mjs', start: 23, end: 23 },
    { file: 'color.mjs', start: 31, end: 42 },
    { file: 'color.mjs', start: 50, end: 50 },
    { file: 'my file.mjs', start: 1, end: 1 },
    { file: 'a"b.mjs', start: 2, end: 2 },
  ]);
  assert.deepEqual(parseDiff(''), []);
});

test('parseDiff reads the header of a hunk at the start of a line only', () => {
  const diff = [
    'diff --git color.mjs color.mjs',
    '--- color.mjs',
    '+++ color.mjs',
    // Two lines removed, none added: each removed line reads like the header of a hunk.
    '@@ -20,2 +19,0 @@',
    '-@@ -1 +5 @@',
    '-// @@ -1 +9,2 @@',
    // A file whose name reads like one too, in the three lines that name it.
    'diff --git a @@ -7 +7,3 @@.mjs a @@ -7 +7,3 @@.mjs',
    '--- a @@ -7 +7,3 @@.mjs\t',
    '+++ a @@ -7 +7,3 @@.mjs\t',
    '@@ -2 +2 @@',
    '-a',
    '+b',
    '',
  ].join('\n');
  assert.deepEqual(parseDiff(diff), [{ file: 'a @@ -7 +7,3 @@.mjs', start: 2, end: 2 }]);
});

test('parseDiff counts the lines of context of a hunk, and reads the next hunk and the next file after them', () => {
  const diff = [
    // `git diff -U3`: the two changes of color.mjs are one hunk, with the lines around them.
    'diff --git color.mjs color.mjs',
    '--- color.mjs',
    '+++ color.mjs',
    '@@ -1,7 +1,7 @@',
    ' one',
    '-two',
    '+2',
    ' three',
    ' four',
    '-five',
    '+5',
    ' six',
    ' seven',
    // The mark of a file that ends without a line break is no line of the new file, wherever it
    // stands: the added line after it, which reads like a header, is the last of its hunk.
    'diff --git gate.mjs gate.mjs',
    '--- gate.mjs',
    '+++ gate.mjs',
    '@@ -2,2 +2,2 @@',
    ' two',
    '-three',
    '\\ No newline at end of file',
    '+++ three',
    '@@ -9 +9 @@',
    '-nine',
    '+9',
    'diff --git marks.mjs marks.mjs',
    '--- marks.mjs',
    '+++ marks.mjs',
    '@@ -3 +3 @@',
    '-three',
    '+3',
    '',
  ].join('\n');
  assert.deepEqual(parseDiff(diff), [
    { file: 'color.mjs', start: 1, end: 7 },
    { file: 'gate.mjs', start: 2, end: 3 },
    { file: 'gate.mjs', start: 9, end: 9 },
    { file: 'marks.mjs', start: 3, end: 3 },
  ]);
});

test('upstream is the branch that a PR merges into, origin/main elsewhere', () => {
  assert.equal(upstream({}), 'origin/main');
  assert.equal(upstream({ GITHUB_BASE_REF: '' }), 'origin/main');
  assert.equal(upstream({ GITHUB_BASE_REF: 'feat/x' }), 'origin/feat/x');
});

test('count gives the mutants that Stryker tested, without those that a comment disabled', () => {
  assert.equal(count(report('Killed', 'Ignored', 'Timeout')), 2);
  assert.equal(count(report('Killed', 'Killed', 'Survived')), 3);
  assert.equal(count({ files: {} }), 0);
});

// A git that answers each command from `answers`, by its name, and notes the calls: `ls-files`
// lists its paths as git does, ended by NUL with `-z` and by a line break without.
function git(answers) {
  const calls = [];
  const run = (args, cwd) => {
    const command = args.find((arg) => ['merge-base', 'diff', 'ls-files'].includes(arg));
    calls.push({ command, args, cwd });
    const answer = answers[command];
    if (answer instanceof Error) throw answer;
    if (command !== 'ls-files') return answer;
    return answer.map((path) => `${path}${args.includes('-z') ? '\0' : '\n'}`).join('');
  };
  return { calls, run };
}

// The state of one run of main: a directory, a stryker, a git and what main says.
function setup(does, answers = {}) {
  const cwd = scratch();
  const bin = standIn();
  const { calls, run } = git({
    'merge-base': '0123abc\n',
    diff: DIFF,
    'ls-files': ['new.mjs', 'tests/new.test.mjs', 'notes.txt'],
    ...answers,
  });
  const lines = [];
  const env = { PATH: `${bin}:${process.env.PATH}`, STRYKER_DOES: does, STRYKER_REPORT: fixture() };
  const go = (more = {}) => main({ cwd, env: { ...env, ...more }, run, log: (line) => lines.push(line) });
  return { bin, calls, cwd, go, lines };
}

test('main mutates the changed lines and the new files, then says how many mutants Stryker tested', () => {
  const { bin, calls, cwd, go, lines } = setup('pass');
  assert.equal(go({ GITHUB_BASE_REF: 'feat/x' }), 0);
  assert.deepEqual(mutated(bin), [...RANGES, 'new.mjs'].sort());
  assert.deepEqual(noted(bin, 'cwd'), [realpathSync(cwd)]);
  assert.deepEqual(lines, ['mutate-diff: 2 mutants tested']);
  // The diff starts from the merge base of HEAD and of the branch that the PR merges into, and
  // git reads it from the directory of the lane.
  const args = (command) => calls.filter((call) => call.command === command).map((call) => call.args);
  assert.deepEqual(
    args('merge-base').map((words) => words.slice(-3)),
    [['merge-base', 'HEAD', 'origin/feat/x']],
  );
  assert.deepEqual(
    args('diff').map((words) => words.includes('0123abc')),
    [true],
  );
  assert.deepEqual([...new Set(calls.map((call) => call.cwd))], [cwd]);
});

test('main runs the stryker of the environment it is given, not the one of its own process', () => {
  const { bin, go } = setup('pass');
  assert.equal(go(), 0);
  assert.deepEqual(noted(bin, 'cwd')?.length, 1);
  assert.equal(noted(WITNESS, 'ran'), null);
});

test('main refuses a module whose name Stryker would read as several entries or as a pattern', () => {
  for (const mark of [',', '*', '?', '[', ']', '{', '}', '!', '\\']) {
    const name = `a${mark}b.mjs`;
    // git writes a name with a backslash as a C string.
    const header = mark === '\\' ? JSON.stringify(name) : name;
    const changed = ['--- /dev/null', `+++ ${header}`, '@@ -0,0 +1 @@', '+one', ''].join('\n');
    // A changed module, then one that git does not track yet.
    for (const answers of [
      { diff: changed, 'ls-files': [] },
      { diff: '', 'ls-files': [name] },
    ]) {
      const { bin, go, lines } = setup('pass', answers);
      assert.equal(go(), 2, name);
      assert.deepEqual(lines, [`mutate-diff: Stryker cannot mutate ${name}: it splits --mutate on commas and reads each entry as a pattern`]);
      assert.equal(noted(bin, 'calls'), null);
    }
  }
});

test('main takes any name of a file that Stryker does not mutate', () => {
  const { bin, go, lines } = setup('fail', { diff: '', 'ls-files': ['tests/a,b.test.mjs', 'notes [draft]!.txt', 'pictograms/a*b.mjs'] });
  assert.equal(go(), 0);
  assert.deepEqual(lines, ['mutate-diff: nothing to mutate, no line changed since 0123abc']);
  assert.equal(noted(bin, 'calls'), null);
});

test('main never reads the report of an earlier run', () => {
  const { cwd, go, lines } = setup('nothing');
  write(cwd, { [REPORT]: JSON.stringify(report('Killed')) });
  assert.equal(go(), 2);
  assert.equal(lines.length, 1);
  assert.match(lines[0], /^mutate-diff: no report of Stryker: ENOENT/);
});

test('main fails as Stryker does, and does not say what it tested', () => {
  const { go, lines } = setup('fail');
  assert.equal(go(), 3);
  assert.deepEqual(lines, ['mutate-diff: stryker failed: exit code 3']);
});

test('main fails when a signal stops Stryker', () => {
  const { go, lines } = setup('stop');
  assert.equal(go(), 1);
  assert.deepEqual(lines, ['mutate-diff: stryker failed: SIGTERM']);
});

test('main fails when Stryker cannot start', () => {
  const { go, lines } = setup('pass');
  assert.equal(go({ PATH: scratch() }), 2);
  assert.equal(lines.length, 1);
  assert.match(lines[0], /^mutate-diff: could not start stryker: .*ENOENT/);
});

// Lines removed from a module, a changed test and a changed config: no new line to mutate.
const NO_NEW_LINE = [
  'diff --git color.mjs color.mjs',
  '--- color.mjs',
  '+++ color.mjs',
  '@@ -20,2 +19,0 @@',
  '-gone',
  '-gone too',
  'diff --git tests/color.test.mjs tests/color.test.mjs',
  '--- tests/color.test.mjs',
  '+++ tests/color.test.mjs',
  '@@ -1 +1 @@',
  '-a',
  '+b',
  'diff --git stryker.config.mjs stryker.config.mjs',
  '--- stryker.config.mjs',
  '+++ stryker.config.mjs',
  '@@ -1 +1 @@',
  '-a',
  '+b',
  '',
].join('\n');

test('main passes without running Stryker when no line of a mutated file changed', () => {
  for (const diff of ['', NO_NEW_LINE]) {
    const { bin, go, lines } = setup('fail', { diff, 'ls-files': ['tests/new.test.mjs', 'tokens.json'] });
    assert.equal(go(), 0);
    assert.deepEqual(lines, ['mutate-diff: nothing to mutate, no line changed since 0123abc']);
    assert.equal(noted(bin, 'calls'), null);
  }
});

test('main fails with the reason of git when git fails', () => {
  const fatal = new Error('fatal: Not a valid object name origin/main');
  const { bin, go, lines } = setup('pass', { 'merge-base': fatal });
  assert.equal(go(), 2);
  assert.deepEqual(lines, ['mutate-diff: fatal: Not a valid object name origin/main']);
  assert.equal(noted(bin, 'calls'), null);
});

// A repository of git with a design/ and files around it, on a branch whose upstream went on
// after the branch point: origin/main changes marks.mjs, the branch does not.
function repository() {
  const root = scratch();
  const identity = ['-c', 'user.name=test', '-c', 'user.email=test@example.invalid', '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null'];
  const run = (...args) => execFileSync('git', [...identity, ...args], { cwd: root, encoding: 'utf8', env: ENV }).trim();
  run('init', '-q');
  write(root, {
    'design/color.mjs': 'one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine\n',
    'design/gate.mjs': 'one\ntwo\nthree\n',
    'design/old.mjs': 'one\ntwo\nthree\n',
    'design/marks.mjs': 'one\n',
    'design/my file.mjs': 'one\n',
    'design/été.mjs': 'one\n',
    'design/stryker.config.mjs': 'one\n',
    'design/tokens.json': '{}\n',
    'design/tests/color.test.mjs': 'one\n',
    'style/style.mjs': 'one\n',
    'root.mjs': 'one\n',
  });
  run('add', '-A');
  run('commit', '-q', '-m', 'base');
  const base = run('rev-parse', 'HEAD');
  write(root, { 'design/marks.mjs': 'upstream\n' });
  run('commit', '-q', '-a', '-m', 'upstream');
  run('update-ref', 'refs/remotes/origin/main', 'HEAD');
  run('reset', '-q', '--hard', base);
  return { root, design: join(root, 'design'), run, base };
}

test('main reads the changes of the branch in design/, committed or not, whatever the config of git says', () => {
  const { root, design, run } = repository();
  // Committed: the first line of a module, and a module renamed as it is.
  run('mv', 'design/old.mjs', 'design/renamed.mjs');
  write(design, { 'color.mjs': '1\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine\n' });
  run('commit', '-q', '-a', '-m', 'branch');
  // In the working tree: a block in the middle and the last line of that module, a module removed,
  // one that git does not track yet, one that `git add -N` shows, names that git quotes, and what
  // Stryker does not mutate: a test, the tokens, its config, and files outside design/.
  write(root, {
    'design/color.mjs': '1\ntwo\nthree\n4\n5\nsix\nseven\neight\n9\n',
    'design/my file.mjs': '1\n',
    'design/été.mjs': '1\n',
    'design/new.mjs': 'one\ntwo\n',
    'design/added.mjs': 'one\ntwo\n',
    'design/stryker.config.mjs': '1\n',
    'design/tokens.json': '[]\n',
    'design/tests/color.test.mjs': '1\n',
    'design/tests/new.test.mjs': 'one\n',
    'style/style.mjs': '1\n',
    'style/new.mjs': 'one\n',
    'root.mjs': '1\n',
  });
  run('rm', '-q', 'design/gate.mjs');
  run('add', '-N', 'design/added.mjs');
  // A config of git that colours the diff, renames its prefixes, follows renames and copies,
  // hands the diff to another program, and asks for lines of context, as its environment does.
  write(root, { 'external.sh': '#!/bin/sh\necho external\n' });
  chmodSync(join(root, 'external.sh'), 0o755);
  for (const [name, value] of Object.entries({
    'color.ui': 'always',
    'color.diff': 'always',
    'diff.mnemonicPrefix': 'true',
    'diff.renames': 'copies',
    'diff.external': join(root, 'external.sh'),
    'diff.context': '3',
    'diff.interHunkContext': '3',
  })) {
    run('config', name, value);
  }
  const bin = standIn();
  const lines = [];
  const env = { ...ENV, PATH: `${bin}:${process.env.PATH}`, STRYKER_DOES: 'fail', GIT_DIFF_OPTS: '-u3' };
  assert.equal(main({ cwd: design, env, log: (line) => lines.push(line) }), 3);
  assert.deepEqual(
    mutated(bin),
    ['added.mjs:1-2', 'color.mjs:1-1', 'color.mjs:4-5', 'color.mjs:9-9', 'my file.mjs:1-1', 'new.mjs', 'renamed.mjs:1-3', 'été.mjs:1-1'].sort(),
  );
  assert.deepEqual(noted(bin, 'cwd'), [realpathSync(design)]);
  assert.deepEqual(lines, ['mutate-diff: stryker failed: exit code 3']);
});

test('main runs git in the environment it is given', () => {
  const { design } = repository();
  write(design, { 'color.mjs': 'one\n2\nthree\nfour\nfive\nsix\nseven\neight\nnine\n' });
  const bin = standIn();
  const lines = [];
  // A GIT_DIR that is no repository: the git of this process would read the one of design/.
  const env = { ...ENV, PATH: `${bin}:${process.env.PATH}`, STRYKER_DOES: 'fail', GIT_DIR: join(scratch(), 'none') };
  assert.equal(main({ cwd: design, env, log: (line) => lines.push(line) }), 2);
  assert.equal(lines.length, 1);
  assert.match(lines[0], /^mutate-diff: .*not a git repository/s);
  assert.equal(noted(bin, 'calls'), null);
});

// Runs `node <args>` in `cwd`, as npm runs the script: with a stryker on the PATH that does `does`.
function node(args, cwd, does) {
  const bin = standIn();
  const env = { ...ENV, PATH: `${bin}:${process.env.PATH}`, STRYKER_DOES: does, STRYKER_REPORT: fixture(), STRYKER_SAYS: 'output of stryker' };
  // What the child writes on stderr shows in the output of the tests.
  const { status, stdout } = spawnSync(process.execPath, args, { cwd, env, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] });
  return { bin, status, stdout };
}

test('the command mutates the changed line, lets the output of Stryker through, and exits with 0', () => {
  const { design } = repository();
  write(design, { 'color.mjs': 'one\n2\nthree\nfour\nfive\nsix\nseven\neight\nnine\n' });
  const { bin, status, stdout } = node([SCRIPT], design, 'pass');
  assert.equal(stdout, 'output of stryker\nmutate-diff: 2 mutants tested\n');
  assert.equal(status, 0);
  assert.deepEqual(mutated(bin), ['color.mjs:2-2']);
});

test('the command exits with the code of a Stryker that fails, as on a missed mutant', () => {
  const { design } = repository();
  write(design, { 'color.mjs': 'one\n2\nthree\nfour\nfive\nsix\nseven\neight\nnine\n' });
  const { status, stdout } = node([SCRIPT], design, 'fail');
  assert.equal(stdout, 'output of stryker\nmutate-diff: stryker failed: exit code 3\n');
  assert.equal(status, 3);
});

test('the command says that there is nothing to mutate when the branch changes no module, and exits with 0', () => {
  const { design, base } = repository();
  write(design, { 'tests/color.test.mjs': '1\n', 'tokens.json': '[]\n' });
  const { bin, status, stdout } = node([SCRIPT], design, 'fail');
  assert.equal(stdout, `mutate-diff: nothing to mutate, no line changed since ${base}\n`);
  assert.equal(status, 0);
  assert.equal(noted(bin, 'calls'), null);
});

test('importing the script runs nothing', () => {
  const { design } = repository();
  write(design, { 'color.mjs': 'one\n2\nthree\nfour\nfive\nsix\nseven\neight\nnine\n' });
  const load = `const script = await import(${JSON.stringify(pathToFileURL(SCRIPT).href)}); console.log(typeof script.main);`;
  const { bin, status, stdout } = node(['--input-type=module', '--eval', load], design, 'fail');
  assert.equal(stdout, 'function\n');
  assert.equal(status, 0);
  assert.equal(noted(bin, 'calls'), null);
});

test('npm runs the mutation of the diff as test:mutation, and the full one as test:mutation:full', () => {
  const { scripts } = JSON.parse(readFileSync(join(DESIGN, 'package.json'), 'utf8'));
  assert.equal(scripts['test:mutation'], 'node mutate-diff.mjs');
  assert.equal(scripts['test:mutation:full'], 'stryker run');
});

test('Stryker writes the JSON report that the script counts, and fails under a score of 100', () => {
  assert.ok(STRYKER.reporters.includes('json'), `the reporters are ${STRYKER.reporters}`);
  assert.equal(STRYKER.jsonReporter?.fileName, REPORT);
  assert.equal(STRYKER.thresholds.break, 100);
});
