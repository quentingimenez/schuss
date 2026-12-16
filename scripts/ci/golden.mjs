// Golden fixtures (fixtures/golden/) never change once on main. Run by the repository tests
// (scripts/tests/golden.test.mjs), so by the repo checks and `cargo xtask verify`.
//
// Rules:
// - the work is compared with the merge base of HEAD and origin/main, as the commit check and
//   the mutation of the diff do; without origin/main, git fails and so does the check;
// - twice: the committed tree, which no filter of the work tree (.gitattributes, autocrlf) can
//   hide, and the work tree, for what is not committed yet;
// - on a golden path, only a plain file (mode 100644) may be added: an edit, a deletion, a change
//   of mode or type, an added link, executable or submodule are refused;
// - the README of the folder may be edited, to list a new fixture, never deleted.

import { execFileSync } from 'node:child_process';

export const GOLDEN = 'fixtures/golden/';
export const README = `${GOLDEN}README.md`;
const PLAIN = '100644';

// Runs git in `root` and returns its output.
export const git = (root, ...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' });

// The entries of a `git diff --raw -z` output: [{ mode, status, path }], with the new mode.
export function entries(raw) {
  const fields = raw.split('\0');
  const list = [];
  for (let index = 0; index + 1 < fields.length; index += 2) {
    // `:<old mode> <new mode> <old blob> <new blob> <status>`
    const [, mode, , , status] = fields[index].split(' ');
    list.push({ mode, status, path: fields[index + 1] });
  }
  return list;
}

// The entries that change a golden fixture in a refused way.
export function refused(list) {
  return list.filter(({ mode, status, path }) => {
    if (!path.startsWith(GOLDEN)) return false;
    if (path === README) return status !== 'M';
    return status !== 'A' || mode !== PLAIN;
  });
}

// The refused changes to golden fixtures since the merge base of HEAD and origin/main: in the
// committed tree, and in the work tree.
export function goldenChanges(root) {
  const base = git(root, 'merge-base', 'HEAD', 'origin/main').trim();
  const diff = (...range) => refused(entries(git(root, 'diff', '--raw', '-z', '--no-renames', ...range, '--', GOLDEN)));
  return { tree: diff(base, 'HEAD'), work: diff(base) };
}
