// Helpers of the tests of scripts/: stand-ins for the programs that a script starts by name, a git
// repository, and the environment that a child process needs to run the mutant of Stryker.
import { execFileSync } from 'node:child_process';
import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

// A new empty directory.
export function scratch() {
  return mkdtempSync(join(tmpdir(), 'schuss-web-'));
}

// Writes `files` (path → text) under `root`.
export function write(root, files) {
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
}

// A directory of shell scripts, one per entry of `programs` (name → body). Before its body, each
// one notes its arguments, its directory, its E2E_PORT and what its stdout is (Linux), one line per
// call, in `<name>.calls`, `<name>.cwd`, `<name>.port` and `<name>.stdout` of the directory.
export function standIns(programs) {
  const dir = scratch();
  for (const [name, body] of Object.entries(programs)) {
    const note = (what, value) => `printf '%s\\n' "${value}" >> '${join(dir, `${name}.${what}`)}'`;
    writeFileSync(
      join(dir, name),
      [
        '#!/bin/sh',
        note('calls', '$*'),
        note('cwd', '$(pwd -P)'),
        note('port', '$E2E_PORT'),
        note('stdout', '$(readlink /proc/$$/fd/1)'),
        body,
        '',
      ].join('\n'),
    );
    chmodSync(join(dir, name), 0o755);
  }
  return dir;
}

// The lines that a stand-in of `dir` noted in `<name>.<what>`, or null when it never ran.
export function noted(dir, name, what) {
  try {
    return readFileSync(join(dir, `${name}.${what}`), 'utf8')
      .split('\n')
      .slice(0, -1);
  } catch {
    return null;
  }
}

// A git repository whose web/ holds `files`, committed, with origin/main at that commit.
export function repository(files) {
  const root = scratch();
  const git = (...args) =>
    execFileSync(
      'git',
      [
        '-c',
        'user.name=test',
        '-c',
        'user.email=test@example.invalid',
        '-c',
        'commit.gpgsign=false',
        '-c',
        'core.hooksPath=/dev/null',
        ...args,
      ],
      { cwd: root, encoding: 'utf8' },
    );
  git('init', '-q');
  write(join(root, 'web'), files);
  git('add', '-A');
  git('commit', '-q', '-m', 'base');
  git('update-ref', 'refs/remotes/origin/main', 'HEAD');
  return { root, web: join(root, 'web'), git };
}

// What the stdout of this process is (Linux): a stand-in whose output goes through has the same.
export function stdout() {
  return readlinkSync('/proc/self/fd/1');
}

// Under Stryker, the mutant that is active in this process, for a child that runs a script of the
// lane: Stryker mutates in place, and the code that the child loads reads its mutant from there.
export function activeMutant() {
  return { __STRYKER_ACTIVE_MUTANT__: globalThis.__stryker__?.activeMutant ?? '' };
}
