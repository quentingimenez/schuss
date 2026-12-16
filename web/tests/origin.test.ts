import { expect, test } from 'vitest';

import { inPreview } from '../e2e/origin';

const BASE = 'http://127.0.0.1:4180';

test.each([
  [`${BASE}/`, true],
  [`${BASE}/assets/index.js?v=1`, true],
  [BASE, true],
  ['http://127.0.0.1:41800/assets/index.js', false],
  ['http://127.0.0.1:4180@other.host/', false],
  ['https://127.0.0.1:4180/', false],
  ['http://localhost:4180/', false],
  ['https://fonts.googleapis.com/css2?family=Archivo', false],
])('%s is in the preview: %s', (url, expected) => {
  expect(inPreview(url, BASE)).toBe(expected);
});
