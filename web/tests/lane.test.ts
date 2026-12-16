// The rules of the lane (web/CLAUDE.md) that the code of the app could break without another test
// failing: its colours come from the theme of design/dist, its texts from strings/fr.json.
import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import ts from 'typescript';
import { expect, test } from 'vitest';

const read = (path: string) => readFileSync(resolve(import.meta.dirname, path), 'utf8');

const THEME = read('../../design/dist/schuss-theme.css');

// The code of the app, without its tests.
const SOURCES = readdirSync(resolve(import.meta.dirname, '../src'), {
  recursive: true,
  encoding: 'utf8',
})
  .map((path) => path.replaceAll('\\', '/'))
  .filter((path) => /\.(tsx?|css)$/.test(path) && !/\.test\.tsx?$/.test(path))
  .map((path) => ({ path, text: read(`../src/${path}`) }));

test('every variable of the theme that the app reads exists in design/dist/schuss-theme.css', () => {
  const defined = new Set([...THEME.matchAll(/(--schuss-[\w-]+)\s*:/g)].map((match) => match[1]));
  const used = SOURCES.flatMap(({ text }) =>
    [...text.matchAll(/var\(\s*(--schuss-[\w-]+)/g)].map((match) => match[1]),
  );
  expect(used.length).toBeGreaterThan(0);
  expect(used.filter((name) => !defined.has(name))).toEqual([]);
});

// A colour written as such: hexadecimal, or a colour function of CSS.
const COLOUR = /#[\da-f]{3,8}\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/i;

test('the app writes no colour, only the variables of the theme', () => {
  expect(SOURCES.filter(({ text }) => COLOUR.test(text)).map(({ path }) => path)).toEqual([]);
});

// The attributes whose value a user reads or hears.
const TEXT_ATTRIBUTES = new Set([
  'alt',
  'title',
  'placeholder',
  'aria-label',
  'aria-description',
  'aria-placeholder',
  'aria-roledescription',
  'aria-valuetext',
]);

// The texts that a view writes itself: JSX text, a string literal in braces, or the value of an
// attribute that a user reads.
function writtenTexts(path: string, text: string): string[] {
  const found: string[] = [];
  const visit = (node: ts.Node): void => {
    if (ts.isJsxText(node) && node.text.trim() !== '') {
      found.push(node.text.trim());
    } else if (
      ts.isJsxExpression(node) &&
      node.expression &&
      ts.isStringLiteralLike(node.expression)
    ) {
      found.push(node.expression.text);
    } else if (
      ts.isJsxAttribute(node) &&
      TEXT_ATTRIBUTES.has(node.name.getText()) &&
      node.initializer &&
      ts.isStringLiteral(node.initializer)
    ) {
      found.push(node.initializer.text);
    }
    ts.forEachChild(node, visit);
  };
  visit(ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX));
  return found;
}

test('the views write no text: every text comes from strings/fr.json', () => {
  const views = SOURCES.filter(({ path }) => path.endsWith('.tsx'));
  expect(views.length).toBeGreaterThan(0);
  const written = views.flatMap(({ path, text }) =>
    writtenTexts(path, text).map((found) => `${path}: ${found}`),
  );
  expect(written).toEqual([]);
});
