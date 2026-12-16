// Mutation testing of the lines of web/ that the branch changes: `npm run test:mutation`.
// StrykerJS cannot mutate a diff: this script gives it the changed lines as `--mutate` ranges
// (`path:start-end`), and the untracked files whole, of the app and of the scripts of the lane.
// The base is the merge base of HEAD with the branch a PR merges into (`GITHUB_BASE_REF` in CI),
// origin/main elsewhere, as for the Rust mutation of `cargo xtask verify`. Stryker
// (stryker.config.mjs) fails on any mutant left undetected. The last line says how many mutants
// Stryker tested, from its JSON report, or that there was nothing to mutate: `cargo xtask verify`
// reads it. Exit code: 0 when Stryker passes, or when no line changed; Stryker's code when it
// fails, 1 when a signal stops it; 2 when git fails, when Stryker cannot start or writes no report.
import { execFileSync, spawnSync } from 'node:child_process';
import { readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';

// Where Stryker writes its JSON report, from web/ (stryker.config.mjs).
export const REPORT = 'reports/mutation/mutation.json';

// The code that Stryker mutates: the app, without its tests, its test setup, its type declarations
// and its entry point, which the end-to-end tests cover; and the scripts of the lane, without
// their tests.
export function mutable(file) {
  if (file.startsWith('scripts/')) return file.endsWith('.mjs') && !file.endsWith('.test.mjs');
  return (
    file.startsWith('src/') &&
    (file.endsWith('.ts') || file.endsWith('.tsx')) &&
    !file.endsWith('.d.ts') &&
    !file.endsWith('.test.ts') &&
    !file.endsWith('.test.tsx') &&
    !file.startsWith('src/test/') &&
    file !== 'src/main.tsx'
  );
}

// The path of a `+++ ` line of `git diff --no-prefix`: git ends a path that holds a space with a
// tab, and writes a path with a quote, a backslash or a control character as a C string, which
// JSON reads but for a control character: that fails the run rather than skip the file.
export function newPath(header) {
  const path = header.endsWith('\t') ? header.slice(0, -1) : header;
  return path[0] === '"' ? JSON.parse(path) : path;
}

// The new lines of each hunk of `git diff -U0 --no-prefix`, in the files that Stryker mutates. A
// hunk lists its removed lines, then its added ones: counting the added ones tells where it ends,
// so that an added line is never read as a header.
export function parseDiff(text) {
  const ranges = [];
  let file;
  let pending = 0;
  for (const line of text.split('\n')) {
    if (pending > 0) {
      if (line.startsWith('+')) pending -= 1;
      continue;
    }
    if (line.startsWith('+++ ')) {
      file = newPath(line.slice(4));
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

// The mutants that Stryker tested, from its JSON report: all but those that a comment disabled.
export function count(report) {
  return Object.values(report.files)
    .flatMap((file) => file.mutants)
    .filter((mutant) => mutant.status !== 'Ignored').length;
}

function git(args, cwd) {
  return execFileSync('git', ['-c', 'core.quotePath=false', ...args], {
    cwd,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
}

export function main({
  cwd = process.cwd(),
  env = process.env,
  run = git,
  log = console.log,
} = {}) {
  let base;
  let entries;
  try {
    base = run(['merge-base', 'HEAD', upstream(env)], cwd).trim();
    const diff = run(
      [
        'diff',
        '-U0',
        '--relative',
        '--no-prefix',
        '--no-color',
        '--no-ext-diff',
        '--no-renames',
        base,
        '--',
      ],
      cwd,
    );
    const untracked = run(['ls-files', '-z', '--others', '--exclude-standard'], cwd).split('\0');
    entries = [
      ...parseDiff(diff).map(({ file, start, end }) => `${file}:${start}-${end}`),
      ...untracked.filter(mutable),
    ];
  } catch (error) {
    log(`mutate-diff: ${error.message}`);
    return 2;
  }
  if (entries.length === 0) {
    log(`mutate-diff: nothing to mutate, no line changed since ${base}`);
    return 0;
  }
  const report = join(cwd, REPORT);
  rmSync(report, { force: true });
  const stryker = spawnSync('stryker', ['run', '--mutate', entries.join(',')], {
    cwd,
    env,
    stdio: 'inherit',
  });
  if (stryker.error) {
    log(`mutate-diff: could not start stryker: ${stryker.error.message}`);
    return 2;
  }
  if (stryker.status !== 0) {
    log(`mutate-diff: stryker failed: ${stryker.signal ?? `exit code ${stryker.status}`}`);
    return stryker.status ?? 1;
  }
  let tested;
  try {
    tested = count(JSON.parse(String(readFileSync(report))));
  } catch (error) {
    log(`mutate-diff: no report of Stryker: ${error.message}`);
    return 2;
  }
  log(`mutate-diff: ${tested} mutants tested`);
  return 0;
}

if (import.meta.main) process.exitCode = main();
