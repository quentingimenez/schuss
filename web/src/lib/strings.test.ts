import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, test } from 'vitest';

import { type TextKey, text } from './strings';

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
