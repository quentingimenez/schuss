// Mutation testing of the lines of design/ that the branch changes: `npm run test:mutation`.
// StrykerJS cannot mutate a diff: this script gives it the changed lines as `--mutate` ranges
// (`path:start-end`), and the untracked files whole, of the modules that the full mutation mutates
// (stryker.config.mjs, `npm run test:mutation:full`). The base is the merge base of HEAD with the
// branch a PR merges into (`GITHUB_BASE_REF` in CI), origin/main elsewhere, as for the Rust
// mutation of `cargo xtask verify`. Stryker fails on any mutant left undetected. The script ends
// on a line that says how many mutants Stryker tested, from its JSON report, or that there was
// nothing to mutate. `cargo xtask verify` notes the last line of the output that says one or the
// other, wherever it stands, and fails a run that passes without one.
// Exit code: 0 when Stryker passes, or when no line changed; Stryker's code when it fails, 1 when
// a signal stops it; 2 when git fails, when Stryker cannot start or writes no report, or when a
// changed module has a name that Stryker would not read as one file.
import { execFileSync, spawnSync } from 'node:child_process';
import { readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';

// Where Stryker writes its JSON report, from design/ (stryker.config.mjs).
export const REPORT = 'reports/mutation/mutation.json';

// Whether Stryker mutates `file`, a path from design/: the modules at the root of the lane, but
// the config of Stryker. Its tests, its pictograms and what it generates are in directories.
export function mutable(file) {
  return !file.includes('/') && file.endsWith('.mjs') && file !== 'stryker.config.mjs';
}

// What a name must not hold: Stryker splits the value of `--mutate` on commas, and reads each
// entry as a glob pattern, where a backslash escapes. It would mutate another file, or none.
const NOT_PLAIN = /[,*?[\]{}!\\]/;

// The path of a `+++ ` line of `git diff --no-prefix`: git ends a path that holds a space with a
// tab, and writes a path with a quote, a backslash or a control character as a C string, which
// JSON reads but for a control character: that fails the run rather than skip the file.
function newPath(header) {
  const path = header.endsWith('\t') ? header.slice(0, -1) : header;
  return path[0] === '"' ? JSON.parse(path) : path;
}

// The new lines of each hunk of `git diff -U0 --no-prefix`, in the files that Stryker mutates. The
// header of a hunk counts the lines of the new file that follow it: counting them tells where the
// hunk ends, so that an added line is never read as a header. A removed line and the mark of a
// file that ends without a line break are not lines of the new file. A line of context is one,
// should git write some all the same: the range then holds more lines than changed, never fewer.
export function parseDiff(text) {
  const ranges = [];
  let file;
  let pending = 0;
  for (const line of text.split('\n')) {
    if (pending > 0) {
      if (!line.startsWith('-') && !line.startsWith('\\')) pending -= 1;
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

// Runs git in `cwd`, in the environment `env` but for GIT_DIFF_OPTS, whose lines of context git
// would write whatever `-U0` says.
function git(args, cwd, { GIT_DIFF_OPTS: _, ...env }) {
  return execFileSync('git', ['-c', 'core.quotePath=false', ...args], {
    cwd,
    env,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
}

// Mutates the changed lines, says what it tested, and gives the exit code.
export function main({ cwd = process.cwd(), env = process.env, run = git, log = console.log } = {}) {
  let base;
  let ranges;
  let added;
  try {
    base = run(['merge-base', 'HEAD', upstream(env)], cwd, env).trim();
    const options = ['-U0', '--inter-hunk-context=0', '--relative', '--no-prefix', '--no-color', '--no-ext-diff', '--no-renames'];
    ranges = parseDiff(run(['diff', ...options, base, '--'], cwd, env));
    added = run(['ls-files', '-z', '--others', '--exclude-standard'], cwd, env).split('\0').filter(mutable);
  } catch (error) {
    log(`mutate-diff: ${error.message}`);
    return 2;
  }
  const refused = [...ranges.map(({ file }) => file), ...added].find((file) => NOT_PLAIN.test(file));
  if (refused !== undefined) {
    log(`mutate-diff: Stryker cannot mutate ${refused}: it splits --mutate on commas and reads each entry as a pattern`);
    return 2;
  }
  const entries = [...ranges.map(({ file, start, end }) => `${file}:${start}-${end}`), ...added];
  if (entries.length === 0) {
    log(`mutate-diff: nothing to mutate, no line changed since ${base}`);
    return 0;
  }
  const report = join(cwd, REPORT);
  rmSync(report, { force: true });
  const stryker = spawnSync('stryker', ['run', '--mutate', entries.join(',')], { cwd, env, stdio: 'inherit' });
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
