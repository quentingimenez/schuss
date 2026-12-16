import { describe, expect, test } from 'vitest';

import { main, mutable, parseDiff, upstream } from './mutate-diff.mjs';

describe('mutable', () => {
  test.each([
    ['src/lib/theme.ts', true],
    ['src/App.tsx', true],
    ['src/App.test.tsx', false],
    ['src/lib/theme.test.ts', false],
    ['src/test/setup.ts', false],
    ['src/main.tsx', false],
    ['src/vite-env.d.ts', false],
    ['src/index.css', false],
    ['scripts/mutate-diff.mjs', false],
    ['tests/lane.test.ts', false],
    ['e2e/shell.spec.ts', false],
    ['vite.config.ts', false],
  ])('%s: %s', (file, expected) => {
    expect(mutable(file)).toBe(expected);
  });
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
  'diff --git src/App.test.tsx src/App.test.tsx',
  '--- src/App.test.tsx',
  '+++ src/App.test.tsx',
  '@@ -1 +1 @@',
  '-a',
  '+b',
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
  ]);
});

test('upstream is the branch that a PR merges into, origin/main elsewhere', () => {
  expect(upstream({})).toBe('origin/main');
  expect(upstream({ GITHUB_BASE_REF: '' })).toBe('origin/main');
  expect(upstream({ GITHUB_BASE_REF: 'feat/x' })).toBe('origin/feat/x');
});

// A git that answers each command from `answers`, by its first argument, and records the calls.
function git(answers) {
  const calls = [];
  const run = (args) => {
    calls.push(args.join(' '));
    const answer = answers[args[0]];
    if (answer instanceof Error) throw answer;
    return answer ?? '';
  };
  return { calls, run };
}

describe('main', () => {
  test('mutates the changed ranges and the untracked files, and exits as Stryker does', () => {
    const { calls, run } = git({
      'merge-base': '0123abc\n',
      diff: DIFF,
      'ls-files': 'src/lib/new.ts\nsrc/lib/new.test.ts\nnotes.txt\n',
    });
    const mutated = [];
    const code = main({
      env: { GITHUB_BASE_REF: 'feat/x' },
      run,
      mutate: (ranges) => {
        mutated.push(ranges);
        return 1;
      },
      log: () => {},
    });
    expect(code).toBe(1);
    expect(mutated).toEqual(['src/lib/theme.ts:4-5,src/lib/theme.ts:12-12,src/lib/new.ts']);
    expect(calls).toEqual([
      'merge-base HEAD origin/feat/x',
      'diff -U0 --relative --no-prefix --no-color --no-ext-diff --no-renames 0123abc --',
      'ls-files --others --exclude-standard',
    ]);
  });

  test('passes and says so when no line of the app changed', () => {
    const { run } = git({ 'merge-base': '0123abc\n', 'ls-files': 'src/lib/theme.test.ts\n' });
    const lines = [];
    const code = main({
      env: {},
      run,
      mutate: () => {
        throw new Error('Stryker runs on nothing');
      },
      log: (line) => lines.push(line),
    });
    expect(code).toBe(0);
    expect(lines).toEqual([
      'mutate-diff: no line of the app changed since 0123abc, nothing to mutate',
    ]);
  });

  test('fails with the reason of git when git fails', () => {
    const { run } = git({ 'merge-base': new Error('fatal: Not a valid object name origin/main') });
    const lines = [];
    const code = main({ env: {}, run, mutate: () => 0, log: (line) => lines.push(line) });
    expect(code).toBe(2);
    expect(lines).toEqual(['mutate-diff: fatal: Not a valid object name origin/main']);
  });
});
