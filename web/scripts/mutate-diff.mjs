// Mutation testing of the lines of the app that the branch changes: `npm run test:mutation`.
// StrykerJS cannot mutate a diff: this script gives it the changed lines as `--mutate` ranges
// (`path:start-end`), and the untracked files whole. The base is the merge base of HEAD with the
// branch a PR merges into (`GITHUB_BASE_REF` in CI), origin/main elsewhere, as for the Rust
// mutation of `cargo xtask verify`. Stryker (stryker.config.mjs) fails on any mutant left
// undetected. Exit code: Stryker's; 0 when no line of the app changed, which it says; 2 when git
// fails.
import { execFileSync, spawnSync } from 'node:child_process';

// The code that Stryker mutates: the app, without its tests, its test setup, its type declarations
// and its entry point, which the end-to-end tests cover.
export function mutable(file) {
  return (
    /^src\/.+\.tsx?$/.test(file) &&
    !/\.(test\.tsx?|d\.ts)$/.test(file) &&
    !file.startsWith('src/test/') &&
    file !== 'src/main.tsx'
  );
}

// The new lines of each hunk of `git diff -U0 --no-prefix`, in the files that Stryker mutates. A
// hunk lists its removed lines, then its added ones: counting the added ones tells where it ends,
// so that an added line is never read as a header.
export function parseDiff(text) {
  const ranges = [];
  let file = '';
  let pending = 0;
  for (const line of text.split('\n')) {
    if (pending > 0) {
      if (line.startsWith('+')) pending -= 1;
      continue;
    }
    if (line.startsWith('+++ ')) {
      file = line.slice(4);
      continue;
    }
    const hunk = /^@@ -\S+ \+(\d+)(?:,(\d+))? @@/.exec(line);
    if (hunk) {
      const start = Number(hunk[1]);
      pending = hunk[2] === undefined ? 1 : Number(hunk[2]);
      if (pending > 0 && mutable(file)) ranges.push({ file, start, end: start + pending - 1 });
    }
  }
  return ranges;
}

// The branch that the diff starts from.
export function upstream(env) {
  return env.GITHUB_BASE_REF ? `origin/${env.GITHUB_BASE_REF}` : 'origin/main';
}

function git(args) {
  return execFileSync('git', ['-c', 'core.quotePath=false', ...args], {
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
}

function stryker(mutate) {
  return spawnSync('stryker', ['run', '--mutate', mutate], { stdio: 'inherit' }).status ?? 1;
}

export function main({ env = process.env, run = git, mutate = stryker, log = console.log } = {}) {
  let base;
  let entries;
  try {
    base = run(['merge-base', 'HEAD', upstream(env)]).trim();
    const diff = run([
      'diff',
      '-U0',
      '--relative',
      '--no-prefix',
      '--no-color',
      '--no-ext-diff',
      '--no-renames',
      base,
      '--',
    ]);
    const untracked = run(['ls-files', '--others', '--exclude-standard']).split('\n');
    entries = [
      ...parseDiff(diff).map(({ file, start, end }) => `${file}:${start}-${end}`),
      ...untracked.filter(mutable),
    ];
  } catch (error) {
    log(`mutate-diff: ${error.message}`);
    return 2;
  }
  if (entries.length === 0) {
    log(`mutate-diff: no line of the app changed since ${base}, nothing to mutate`);
    return 0;
  }
  return mutate(entries.join(','));
}

if (import.meta.main) {
  process.exitCode = main();
}
