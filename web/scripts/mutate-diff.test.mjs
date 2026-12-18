import { spawnSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { describe, expect, test } from 'vitest';

import {
  activeMutant,
  noted,
  repository,
  scratch,
  standIns,
  stdout,
  write,
} from '../tests/stand-ins.mjs';
import { REPORT, count, main, mutable, newPath, parseDiff, upstream } from './mutate-diff.mjs';

const SCRIPT = resolve(import.meta.dirname, 'mutate-diff.mjs');

describe('mutable', () => {
  test.each([
    ['src/lib/theme.ts', true],
    ['src/App.tsx', true],
    ['src/lib/my file.ts', true],
    ['scripts/mutate-diff.mjs', true],
    ['scripts/e2e.mjs', true],
    ['src/App.test.tsx', false],
    ['src/lib/theme.test.ts', false],
    ['src/test/setup.ts', false],
    ['src/main.tsx', false],
    ['src/vite-env.d.ts', false],
    ['src/index.css', false],
    ['src/lib/theme.ts.orig', false],
    ['scripts/mutate-diff.test.mjs', false],
    ['scripts/notes.md', false],
    ['tests/stand-ins.mjs', false],
    ['tests/lane.test.ts', false],
    ['e2e/shell.spec.ts', false],
    ['vite.config.ts', false],
    ['stryker.config.mjs', false],
  ])('%s: %s', (file, expected) => {
    expect(mutable(file)).toBe(expected);
  });
});

test.each([
  ['src/lib/theme.ts', 'src/lib/theme.ts'],
  // git ends a path that holds a space with a tab.
  ['src/my file.ts\t', 'src/my file.ts'],
  // and writes a path with a quote or a backslash as a C string.
  ['"src/a\\"b.ts"', 'src/a"b.ts'],
])('newPath reads %j as %j', (header, path) => {
  expect(newPath(header)).toBe(path);
});

// `git diff -U0 --relative --no-prefix` from web/.
const DIFF = [
  'diff --git src/lib/theme.ts src/lib/theme.ts',
  'index 1111111..2222222 100644',
  '--- src/lib/theme.ts',
  '+++ src/lib/theme.ts',
  '@@ -3,0 +4,2 @@ export const THEMES',
  '+const a = 1;',
  // An added line that reads like a header: `++ b`.
  '+++ b',
  '@@ -10 +12 @@ function parsed',
  '-  return {};',
  '+  return null;',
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
  'diff --git src/App.test.tsx src/App.test.tsx',
  '--- src/App.test.tsx',
  '+++ src/App.test.tsx',
  '@@ -1 +1 @@',
  '-a',
  '+b',
  // A file whose name reads like a hunk header, outside any hunk.
  'diff --git src/lib/x @@ -7 +7,3 @@.ts src/lib/x @@ -7 +7,3 @@.ts',
  'new file mode 100644',
  '--- /dev/null',
  '+++ src/my file.ts\t',
  '@@ -0,0 +1 @@',
  '+export const b = 2;',
  'diff --git src/lib/removed.ts src/lib/removed.ts',
  'deleted file mode 100644',
  '--- src/lib/removed.ts',
  '+++ /dev/null',
  '@@ -1 +0,0 @@',
  '-x',
  '',
].join('\n');

test('parseDiff gives the new lines of each hunk of the code that Stryker mutates', () => {
  expect(parseDiff(DIFF)).toEqual([
    { file: 'src/lib/theme.ts', start: 4, end: 5 },
    { file: 'src/lib/theme.ts', start: 12, end: 12 },
    { file: 'src/lib/theme.ts', start: 23, end: 23 },
    { file: 'src/lib/theme.ts', start: 31, end: 42 },
    { file: 'src/my file.ts', start: 1, end: 1 },
  ]);
});

test('upstream is the branch that a PR merges into, origin/main elsewhere', () => {
  expect(upstream({})).toBe('origin/main');
  expect(upstream({ GITHUB_BASE_REF: '' })).toBe('origin/main');
  expect(upstream({ GITHUB_BASE_REF: 'feat/x' })).toBe('origin/feat/x');
});

// A report of Stryker: the mutants of each file, with their status.
const report = (...statuses) => ({
  files: {
    'src/lib/theme.ts': { mutants: statuses.slice(0, 2).map((status) => ({ status })) },
    'scripts/e2e.mjs': { mutants: statuses.slice(2).map((status) => ({ status })) },
  },
});

test('count gives the mutants that Stryker tested, without those that a comment disabled', () => {
  expect(count(report('Killed', 'Ignored', 'Timeout'))).toBe(2);
  expect(count(report('Killed', 'Killed', 'Killed'))).toBe(3);
  expect(count({ files: {} })).toBe(0);
});

// A git that answers each command from `answers`, by its first argument, and notes the calls.
function git(answers) {
  const calls = [];
  const run = (args, cwd) => {
    calls.push(`${cwd}: ${args.join(' ')}`);
    const answer = answers[args[0]];
    if (answer instanceof Error) throw answer;
    return answer ?? '';
  };
  return { calls, run };
}

// A stryker on the PATH that writes a line, then does what STRYKER_DOES says: write the report of
// STRYKER_REPORT and pass, pass without a report, fail with 3, or stop on a signal.
const STRYKER = `echo 'output of stryker'
case "$STRYKER_DOES" in
  pass) mkdir -p reports/mutation && cp "$STRYKER_REPORT" ${REPORT} ;;
  fail) exit 3 ;;
  stop) kill -TERM $$ ;;
esac`;

// The state of one run of main: a directory, a stryker, a git and what main says.
function setup(does, answers = {}) {
  const cwd = scratch();
  const bin = standIns({ stryker: STRYKER });
  const fixture = join(scratch(), 'report.json');
  writeFileSync(fixture, JSON.stringify(report('Killed', 'Ignored', 'Survived')));
  const { calls, run } = git({
    'merge-base': '0123abc\n',
    diff: DIFF,
    'ls-files': 'src/lib/new.ts\0src/lib/new.test.ts\0scripts/tool.mjs\0notes.txt\0',
    ...answers,
  });
  const lines = [];
  const env = {
    PATH: `${bin}:${process.env.PATH ?? ''}`,
    STRYKER_DOES: does,
    STRYKER_REPORT: fixture,
  };
  const go = (more = {}) =>
    main({ cwd, env: { ...env, ...more }, run, log: (line) => lines.push(line) });
  return { bin, calls, cwd, go, lines };
}

describe('main', () => {
  test('mutates the changed ranges and the untracked files, then counts the mutants tested', () => {
    const { bin, calls, cwd, go, lines } = setup('pass');
    expect(go({ GITHUB_BASE_REF: 'feat/x' })).toBe(0);
    expect(calls).toEqual([
      `${cwd}: merge-base HEAD origin/feat/x`,
      `${cwd}: diff -U0 --relative --no-prefix --no-color --no-ext-diff --no-renames 0123abc --`,
      `${cwd}: ls-files -z --others --exclude-standard`,
    ]);
    expect(noted(bin, 'stryker', 'calls')).toEqual([
      'run --mutate src/lib/theme.ts:4-5,src/lib/theme.ts:12-12,src/lib/theme.ts:23-23,' +
        'src/lib/theme.ts:31-42,src/my file.ts:1-1,src/lib/new.ts,scripts/tool.mjs',
    ]);
    expect(noted(bin, 'stryker', 'cwd')).toEqual([cwd]);
    // The output of Stryker goes through, as it comes.
    expect(noted(bin, 'stryker', 'stdout')).toEqual([stdout()]);
    expect(lines).toEqual(['mutate-diff: 2 mutants tested']);
  });

  test('never reads the report of an earlier run', () => {
    const { cwd, go, lines } = setup('nothing');
    write(cwd, { [REPORT]: JSON.stringify(report('Killed')) });
    expect(go()).toBe(2);
    expect(lines).toEqual([expect.stringMatching(/^mutate-diff: no report of Stryker: ENOENT/)]);
  });

  test('fails as Stryker does', () => {
    const { go, lines } = setup('fail');
    expect(go()).toBe(3);
    expect(lines).toEqual(['mutate-diff: stryker failed: exit code 3']);
  });

  test('fails when a signal stops Stryker', () => {
    const { go, lines } = setup('stop');
    expect(go()).toBe(1);
    expect(lines).toEqual(['mutate-diff: stryker failed: SIGTERM']);
  });

  test('fails when Stryker cannot start', () => {
    const { go, lines } = setup('pass');
    expect(go({ PATH: scratch() })).toBe(2);
    expect(lines).toEqual([
      expect.stringMatching(/^mutate-diff: could not start stryker: .*ENOENT/),
    ]);
  });

  test('passes and says so when no line of the app or of its scripts changed', () => {
    const { bin, go, lines } = setup('fail', { diff: '', 'ls-files': 'src/lib/a.test.ts\0' });
    expect(go()).toBe(0);
    expect(lines).toEqual(['mutate-diff: nothing to mutate, no line changed since 0123abc']);
    expect(noted(bin, 'stryker', 'calls')).toBeNull();
  });

  test('fails with the reason of git when git fails', () => {
    const fatal = new Error('fatal: Not a valid object name origin/main');
    const { bin, go, lines } = setup('pass', { 'merge-base': fatal });
    expect(go()).toBe(2);
    expect(lines).toEqual(['mutate-diff: fatal: Not a valid object name origin/main']);
    expect(noted(bin, 'stryker', 'calls')).toBeNull();
  });
});

// A repository with a change in each kind of file that the diff names.
function changed() {
  const repo = repository({
    'src/lib/a.ts': 'one\ntwo\nthree\n',
    'src/my file.ts': 'one\n',
    'src/lib/été.ts': 'one\n',
    'src/lib/a.test.ts': 'one\n',
  });
  write(repo.web, {
    'src/lib/a.ts': 'one\n2\nthree\n',
    'src/my file.ts': '1\n',
    'src/lib/été.ts': '1\n',
    'src/lib/a.test.ts': '1\n',
    'src/lib/new.ts': 'new\n',
    'scripts/tool.mjs': 'new\n',
  });
  return repo;
}

// The tests that make a repository of git and run git, and the script, in it: about 1.5 s alone,
// more than the 5 s of Vitest when the workspace is busy.
const SLOW = { timeout: 30_000 };

test('the diff of git, read from web/, gives the changed lines and the new files', SLOW, () => {
  const { web } = changed();
  const bin = standIns({ stryker: STRYKER });
  const lines = [];
  const env = { PATH: `${bin}:${process.env.PATH ?? ''}`, STRYKER_DOES: 'fail' };
  expect(main({ cwd: web, env, log: (line) => lines.push(line) })).toBe(3);
  expect(noted(bin, 'stryker', 'calls')).toEqual([
    'run --mutate src/lib/a.ts:2-2,src/lib/été.ts:1-1,src/my file.ts:1-1,scripts/tool.mjs,' +
      'src/lib/new.ts',
  ]);
  expect(lines).toEqual(['mutate-diff: stryker failed: exit code 3']);
});

// The command, as npm runs it, with a stryker that passes, fails, stops on a signal, or is missing.
test.each([
  ['pass', /^output of stryker\nmutate-diff: 2 mutants tested\n$/, 0],
  ['fail', /^output of stryker\nmutate-diff: stryker failed: exit code 3\n$/, 3],
  ['stop', /^output of stryker\nmutate-diff: stryker failed: SIGTERM\n$/, 1],
  ['missing', /^mutate-diff: could not start stryker: .*ENOENT\n$/, 2],
])('the command runs main and exits with its code: stryker %s', SLOW, (does, stdout, status) => {
  const { web } = changed();
  const bin = does === 'missing' ? scratch() : standIns({ stryker: STRYKER });
  const fixture = join(scratch(), 'report.json');
  writeFileSync(fixture, JSON.stringify(report('Killed', 'Ignored', 'Survived')));
  const run = spawnSync(process.execPath, [SCRIPT], {
    cwd: web,
    env: {
      PATH: `${bin}:${process.env.PATH ?? ''}`,
      STRYKER_DOES: does,
      STRYKER_REPORT: fixture,
      ...activeMutant(),
    },
    encoding: 'utf8',
  });
  // The output of Stryker goes through, as it comes.
  expect(run.stdout).toMatch(stdout);
  expect(run.status).toBe(status);
});

test('importing the script runs nothing', () => {
  expect(process.exitCode).toBeUndefined();
});
