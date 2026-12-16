// Guards scripts/ci/stryker-directives.mjs, and the repository with it: a mutant that Stryker
// ignores must say which mutator and why, on the line above the code, so that kill or justify
// cannot turn into a silent `disable all`.
import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { devNull, tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

// git here reads no config of the machine and no variable of a calling git (a hook sets GIT_DIR).
for (const name of Object.keys(process.env)) {
  if (name.startsWith('GIT_')) delete process.env[name];
}
process.env.GIT_CONFIG_GLOBAL = devNull;
process.env.GIT_CONFIG_NOSYSTEM = '1';

const { directiveRefusals, repositoryRefusals, FORM } = await import('../stryker-directives.mjs');

const ROOT = fileURLToPath(new URL('../../..', import.meta.url));
const WHY = `a Stryker directive must be \`${FORM}\`, alone on its line`;
const refusals = (text, path = 'a.mjs') => directiveRefusals(path, text);
const refused = (line, path = 'a.mjs') => [`${path}:${line}: ${WHY}`];

test('the form of a directive is the one the docs and the configs give', () => {
  assert.equal(FORM, '// Stryker disable next-line <Mutator>: <reason>');
});

test('a directive of one mutator, or of several, with a reason, alone on its line, passes', () => {
  assert.deepEqual(refusals('// Stryker disable next-line StringLiteral: equivalent, both decode UTF-8\nf();\n'), []);
  assert.deepEqual(refusals('if (a) {\n  // Stryker disable next-line EqualityOperator,Regex: equivalent, see above\n  f();\n}\n'), []);
  assert.deepEqual(refusals('// Stryker disable next-line Regex: a\r\nf();\r\n'), []);
});

test('a directive that disables every mutator is refused', () => {
  assert.deepEqual(refusals('f();\n// Stryker disable all\ng();\n'), refused(2));
  assert.deepEqual(refusals('// Stryker disable next-line all: equivalent, see above\n'), refused(1));
});

test('a directive without next-line, which disables until the end of the file, is refused', () => {
  assert.deepEqual(refusals('// Stryker disable StringLiteral: equivalent, see above\n'), refused(1));
  assert.deepEqual(refusals('// Stryker restore all\n'), refused(1));
});

test('a directive without a reason, or with a reason of no letter, is refused', () => {
  for (const line of [
    '// Stryker disable next-line StringLiteral',
    '// Stryker disable next-line StringLiteral:',
    '// Stryker disable next-line StringLiteral: ',
    '// Stryker disable next-line StringLiteral: ...',
    '// Stryker disable next-line StringLiteral:equivalent',
    '// Stryker disable next-line StringLiteral:  equivalent',
    '// Stryker disable next-line StringLiteral, Regex: equivalent',
    '// Stryker disable next-line stringLiteral: equivalent',
  ]) {
    assert.deepEqual(refusals(`${line}\n`), refused(1), line);
  }
});

test('a directive in a block comment, even over several lines, is refused', () => {
  assert.deepEqual(refusals('/* Stryker disable next-line StringLiteral: equivalent, see above */\n'), refused(1));
  assert.deepEqual(refusals('f();\n/*\n Stryker disable all\n*/\n'), refused(2));
});

test('a directive after code on its line, even after a string that holds //, is refused', () => {
  assert.deepEqual(refusals('f(); // Stryker disable next-line StringLiteral: equivalent, see above\n'), refused(1));
  assert.deepEqual(refusals("const u = 'http://example.org'; // Stryker disable all\n"), refused(1));
});

test('a directive in another case or spacing, which Stryker may read, is refused', () => {
  for (const line of [
    '// stryker disable all',
    '//  Stryker disable next-line StringLiteral: equivalent, see above',
    '//Stryker  disable next-line StringLiteral: equivalent, see above',
    '// STRYKER RESTORE all',
  ]) {
    assert.deepEqual(refusals(`${line}\n`), refused(1), line);
  }
});

test('each refused directive is reported with its line, once', () => {
  assert.deepEqual(refusals('a();\n// Stryker disable all\nb();\n\n// Stryker restore all\n'), [...refused(2), ...refused(5)]);
});

test('a string, a comment that only names Stryker, or one that quotes the form, is no directive', () => {
  assert.deepEqual(refusals(`// A justified mutant carries a \`${FORM}\` comment.\n`), []);
  assert.deepEqual(refusals('// See the Stryker docs: disable comments are explained there.\n'), []);
  assert.deepEqual(refusals('// Stryker disablement is not a directive.\n'), []);
  assert.deepEqual(refusals("const s = '// Stryker disable all';\n"), []);
  assert.deepEqual(refusals('/** Stryker disable all is refused by the guard. */\n'), []);
});

test('each extension is read with its syntax: TypeScript, JSX, or both', () => {
  for (const path of ['a.ts', 'a.mts', 'a.cts']) {
    assert.deepEqual(refusals('const y = <number>x;\n// Stryker disable all\n', path), refused(2, path), path);
  }
  for (const path of ['a.js', 'a.mjs', 'a.cjs', 'a.jsx']) {
    assert.deepEqual(refusals('const e = <a />;\n// Stryker disable all\n', path), refused(2, path), path);
  }
  // A module, as most files of the repository are, and a script that only a script may be.
  assert.deepEqual(refusals("import a from 'a';\nexport const e = <a />;\n// Stryker disable all\n"), refused(3));
  assert.deepEqual(refusals('with (a) f();\n// Stryker disable all\n', 'a.cjs'), refused(2, 'a.cjs'));
  assert.deepEqual(refusals('const e: unknown = <a />;\n// Stryker disable all\n', 'a.tsx'), refused(2, 'a.tsx'));
});

test('a file that Babel cannot parse is refused, since its comments go unchecked', () => {
  const [refusal, ...rest] = refusals('const = 1;\n');
  assert.deepEqual(rest, []);
  assert.match(refusal, /^a\.mjs: Babel cannot parse it: \S/);
});

// A repository with one commit of `files` (path → text), then `untracked` written after it.
function repository(files, untracked = {}) {
  const root = mkdtempSync(join(tmpdir(), 'directives-'));
  const write = (entries) => {
    for (const [path, text] of Object.entries(entries)) {
      mkdirSync(dirname(join(root, path)), { recursive: true });
      writeFileSync(join(root, path), text);
    }
  };
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' });
  git('init', '-q', '-b', 'main');
  git('config', 'user.email', 'test@example.com');
  git('config', 'user.name', 'test');
  write(files);
  git('add', '-A');
  git('commit', '-q', '-m', 'test: files');
  write(untracked);
  return root;
}

test('the repository check reads every script and source file, committed or not', (t) => {
  const bad = '// Stryker disable all\n';
  const root = repository(
    {
      'a.js': bad,
      'b.mjs': bad,
      'c.cjs': bad,
      'web/src/d.ts': bad,
      'web/src/e.tsx': bad,
      'f.mts': bad,
      'g.cts': bad,
      'h.jsx': bad,
      'notes.md': bad,
      'data.json': bad,
      'mjs': bad,
      '.gitignore': 'ignored/\n',
    },
    { 'new.mjs': bad, 'ignored/x.mjs': bad },
  );
  t.after(() => rmSync(root, { recursive: true, force: true }));
  assert.deepEqual(
    repositoryRefusals(root).sort(),
    ['a.js', 'b.mjs', 'c.cjs', 'f.mts', 'g.cts', 'h.jsx', 'new.mjs', 'web/src/d.ts', 'web/src/e.tsx'].map((path) => `${path}:1: ${WHY}`),
  );
});

test('the repository check passes files with no directive, and skips a deleted file', (t) => {
  const root = repository({ 'a.mjs': 'f();\n', 'gone.mjs': '// Stryker disable all\n' });
  t.after(() => rmSync(root, { recursive: true, force: true }));
  rmSync(join(root, 'gone.mjs'));
  assert.deepEqual(repositoryRefusals(root), []);
});

test('the repository check fails when git cannot list the files', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'directives-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  process.env.GIT_CEILING_DIRECTORIES = dirname(root);
  t.after(() => delete process.env.GIT_CEILING_DIRECTORIES);
  assert.throws(() => repositoryRefusals(root), {
    message: /^git ls-files failed: fatal: not a git repository \(or any of the parent directories\): \.git$/,
  });
});

test('every Stryker directive of this repository has the form', () => {
  assert.deepEqual(repositoryRefusals(ROOT), []);
});
