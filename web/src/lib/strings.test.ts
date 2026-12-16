import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, test } from 'vitest';

import { LOCALE, type TextKey, text } from './strings';

// The contract, read from its file rather than through the import of the app.
const CONTRACT = JSON.parse(
  readFileSync(resolve(import.meta.dirname, '../../../strings/fr.json'), 'utf8'),
) as Record<TextKey, string>;

test('each key gives its text of strings/fr.json', () => {
  const entries = Object.entries(CONTRACT) as [TextKey, string][];
  expect(entries.length).toBeGreaterThan(0);
  for (const [key, value] of entries) {
    expect(text(key)).toBe(value);
  }
});

test('the language of the texts names their file of the contract, and the page is in it', () => {
  const file = resolve(import.meta.dirname, `../../../strings/${LOCALE}.json`);
  expect(JSON.parse(readFileSync(file, 'utf8'))).toEqual(CONTRACT);
  const page = readFileSync(resolve(import.meta.dirname, '../../index.html'), 'utf8');
  expect(page).toContain(`<html lang="${LOCALE}">`);
});
