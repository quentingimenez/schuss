import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/react';
import { delimiter } from 'node:path';
import { afterEach, vi } from 'vitest';

// Vitest runs without globals: Testing Library cannot clean up after each test by itself.
afterEach(cleanup);

// The tests start no program of the project by its name, only stand-ins: under Stryker, a script
// that ran by mistake would otherwise start Stryker itself, Vite or Playwright.
process.env.PATH = (process.env.PATH ?? '')
  .split(delimiter)
  .filter((dir) => !/[\\/]node_modules[\\/]\.bin$/.test(dir))
  .join(delimiter);

// The tests make no request: the app reads its data from the bundle, offline. What would make one
// fails at once, with what was called.
const refused = (api: string) => new Error(`the tests make no request: ${api}`);
vi.stubGlobal('fetch', () => Promise.reject(refused('fetch')));
for (const api of ['XMLHttpRequest', 'WebSocket', 'EventSource']) {
  vi.stubGlobal(api, function offline() {
    throw refused(api);
  });
}
