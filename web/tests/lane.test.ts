// The rules of the lane (web/CLAUDE.md, tests/rules.ts) hold in src/: the colours come from the
// theme of design/dist, the texts from strings/fr.json, the logic of src/lib needs no React.
import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import ts from 'typescript';
import { expect, test } from 'vitest';

import { SRC, THEME, appFiles, problems, program, themeVariables } from './rules';

// Every file of src/, tests included.
const FILES = readdirSync(SRC, { recursive: true, encoding: 'utf8' })
  .map((path) => path.replaceAll('\\', '/'))
  .filter((path) => /\.(tsx?|css)$/.test(path))
  .map((path) => ({ path, text: readFileSync(resolve(SRC, path), 'utf8') }));
const isTest = (path: string) => /\.test\.tsx?$|^test\//.test(path);
const SOURCES = FILES.filter(({ path }) => !isTest(path));

test('every variable of the theme that the app reads exists in design/dist/schuss-theme.css', () => {
  const defined = themeVariables(THEME);
  const used = SOURCES.flatMap(({ text }) =>
    [...text.matchAll(/var\(\s*(--schuss-[\w-]+)/g)].map(([, name]) => String(name)),
  );
  expect(used.length).toBeGreaterThan(0);
  expect(used.filter((name) => !defined.has(name))).toEqual([]);
});

test('the app declares no variable of the theme: design/dist defines them all', () => {
  const declared = SOURCES.filter(({ text }) => /--schuss-[\w-]+\s*:/.test(text));
  expect(declared.map(({ path }) => path)).toEqual([]);
});

// A colour written as such: hexadecimal, or a colour function of CSS.
const COLOUR = /#[\da-f]{3,8}\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/i;

test('the app writes no colour, only the variables of the theme', () => {
  expect(SOURCES.filter(({ text }) => COLOUR.test(text)).map(({ path }) => path)).toEqual([]);
});

// It type-checks the whole app, the types of MapLibre included: longer than the 5 s of Vitest
// when the workspace is busy.
test(
  'the code of the app keeps the rules of its texts, its styles and src/lib',
  { timeout: 30_000 },
  () => {
    const checked = program();
    const checker = checked.getTypeChecker();
    const files = appFiles(checked);
    expect(files.map(({ path }) => path)).toContain('App.tsx');
    expect(files.flatMap(({ path, file }) => problems(path, file, checker))).toEqual([]);
  },
);

test('the tests of the app hold no class that Tailwind would read as an arbitrary value', () => {
  const tests = FILES.filter(({ path }) => isTest(path) && !path.endsWith('.css'));
  expect(tests.length).toBeGreaterThan(0);
  const found = tests.flatMap(({ path, text }) =>
    problems(path, ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true)),
  );
  expect(found).toEqual([]);
});
