import { type ConsoleMessage, test as base, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';

import type { Appearance } from '../src/lib/theme';
import { inPreview } from './origin';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');

// The texts of the contract, read from its file.
export const TEXTS = JSON.parse(read('../../strings/fr.json')) as Record<string, string>;

// The blocks of the theme of design/dist, without its comments: selector, then declarations.
const BLOCKS = [
  ...read('../../design/dist/schuss-theme.css')
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .matchAll(/([^{}]+)\{([^{}]*)\}/g),
].map(([, selector = '', body = '']) => ({ selector: selector.trim(), body }));

// The selector of each palette in the theme, for a root whose scheme the app sets, as it always
// does.
const SELECTORS = {
  givre: { light: ':root', dark: ':root[data-scheme="dark"]' },
  poudreuse: {
    light: ':root[data-theme="poudreuse"]',
    dark: ':root[data-theme="poudreuse"][data-scheme="dark"]',
  },
} as const;

type Token = 'bg' | 'card' | 'text' | 'accent' | 'on-accent' | 'map-base';

// The colour that the contract gives `token` in a palette, as the browser computes it.
export function colour({ theme, scheme }: Appearance, token: Token): string {
  const body = BLOCKS.filter(({ selector }) => selector === SELECTORS[theme][scheme])
    .map((block) => block.body)
    .join(';');
  const hex = new RegExp(`--schuss-${token}:\\s*(#[\\da-f]{6});`).exec(body)?.[1];
  if (hex === undefined) throw new Error(`no --schuss-${token} for ${theme} ${scheme}`);
  return rgb(hex);
}

// A colour `#rrggbb` as the browser computes it.
export function rgb(hex: string): string {
  const [r, g, b] = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
  return `rgb(${String(r)}, ${String(g)}, ${String(b)})`;
}

// Every test fails on an error of the page or of its console, and on a request that leaves the
// preview of the app, from the page or from its service worker: the tests never reach the network.
// A test that makes the requests of `lost` fail on purpose (`test.use({ lost })`) expects what the
// browser says of those requests, and only of them: any other error stays fatal.
export const test = base.extend<{ errors: string[]; lost: RegExp | null }>({
  lost: [null, { option: true }],
  errors: [
    async ({ page, context, baseURL, lost }, use) => {
      const errors: string[] = [];
      const expected = (message: ConsoleMessage) =>
        lost !== null &&
        message.text().startsWith('Failed to load resource') &&
        lost.test(message.location().url);
      page.on('console', (message) => {
        if (message.type() === 'error' && !expected(message)) errors.push(message.text());
      });
      page.on('pageerror', (error) => errors.push(error.message));
      await context.route('**/*', async (route) => {
        const url = route.request().url();
        if (baseURL !== undefined && inPreview(url, baseURL)) return route.continue();
        errors.push(`request outside the preview: ${url}`);
        return route.abort();
      });
      await use(errors);
      expect(errors).toEqual([]);
    },
    { auto: true },
  ],
});

export { expect };
