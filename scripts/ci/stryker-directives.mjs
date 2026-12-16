// The comments that make Stryker ignore a mutant, in every script and source file of the
// repository, committed or not: run by the repo checks and `cargo xtask verify` through
// scripts/ci/tests/stryker-directives.test.mjs.
//
// Why: kill or justify (docs/verification.md) lets a mutant that no test can kill be ignored by
// a comment that names its mutator and says why, on the line above the code. Stryker also reads
// `disable all`, a disable without `next-line` that runs to the end of the file, a directive in
// a block comment or after code, and a directive with no reason: each of those hides mutants
// without a word, and a score of 100 % with it.
//
// Rules:
// - the comments are read by Babel, the parser of Stryker, so a string is never taken for a
//   comment and a comment is never missed;
// - a comment is a directive when its text starts with `Stryker disable` or `Stryker restore`,
//   in any case and spacing (wider than what Stryker reads, never narrower);
// - a directive passes only as FORM, a line comment alone on its line, with its mutators named
//   one by one and a reason that holds a letter;
// - a file the parser cannot read is refused too: its comments would go unchecked.

import { parse } from '@babel/parser';
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { extname, join } from 'node:path';

export const FORM = '// Stryker disable next-line <Mutator>: <reason>';
const WHY = `a Stryker directive must be \`${FORM}\`, alone on its line`;
const DIRECTIVE = /^\s*stryker\s+(?:disable|restore)\b/i;
const VALID = /^ Stryker disable next-line [A-Z][A-Za-z]*(?:,[A-Z][A-Za-z]*)*: (?=.*[A-Za-z])\S/;

// The extensions of the files read, and the syntax each needs: TypeScript, JSX, or both for
// .tsx (a TypeScript cast `<T>x` does not parse as JSX).
const TYPESCRIPT = new Set(['.ts', '.mts', '.cts', '.tsx']);
const JSX = new Set(['.js', '.mjs', '.cjs', '.jsx', '.tsx']);

// The refusals of one file, `<path>:<line>: <why>`, in the order of the file.
export function directiveRefusals(path, text) {
  const extension = extname(path);
  const plugins = [TYPESCRIPT.has(extension) && 'typescript', JSX.has(extension) && 'jsx'].filter(Boolean);
  let comments;
  try {
    ({ comments } = parse(text, { sourceType: 'unambiguous', plugins }));
  } catch (error) {
    return [`${path}: Babel cannot parse it: ${error.message}`];
  }
  return comments
    .filter((comment) => DIRECTIVE.test(comment.value))
    .filter((comment) => {
      const before = text.slice(comment.start - comment.loc.start.column, comment.start);
      return comment.type !== 'CommentLine' || before.trim() !== '' || !VALID.test(comment.value);
    })
    .map((comment) => `${path}:${comment.loc.start.line}: ${WHY}`);
}

// The refusals of every script and source file of the repository at `root`, tracked or not
// ignored, in the order of git; a file deleted from the work tree is skipped.
export function repositoryRefusals(root) {
  const listed = spawnSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard'], {
    cwd: root,
    encoding: 'utf8',
  });
  if (listed.status !== 0) throw new Error(`git ls-files failed: ${listed.stderr.trim()}`);
  return listed.stdout
    .split('\0')
    .filter((path) => (TYPESCRIPT.has(extname(path)) || JSX.has(extname(path))) && existsSync(join(root, path)))
    .flatMap((path) => directiveRefusals(path, readFileSync(join(root, path), 'utf8')));
}
