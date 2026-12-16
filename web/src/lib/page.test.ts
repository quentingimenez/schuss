import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, test } from 'vitest';

import { rootOf } from './page';

const parse = (html: string) => new DOMParser().parseFromString(html, 'text/html');

test('the root of the app is the element of index.html that React renders into', () => {
  const page = parse(readFileSync(resolve(import.meta.dirname, '../../index.html'), 'utf8'));
  const root = rootOf(page);
  expect(root.parentElement).toBe(page.body);
  expect(root.childElementCount).toBe(0);
});

test('a page without the root fails at once, with what is missing', () => {
  expect(() => rootOf(parse('<div id="app"></div>'))).toThrow('index.html has no #root');
});
