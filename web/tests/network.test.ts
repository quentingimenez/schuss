// The tests make no request (src/test/setup.ts): what would make one fails at once.
import { expect, test } from 'vitest';

test('fetch fails without a request', async () => {
  await expect(fetch('http://127.0.0.1:9/')).rejects.toThrow('the tests make no request: fetch');
});

test.each(['XMLHttpRequest', 'WebSocket', 'EventSource'])('%s fails without a request', (api) => {
  const Api = (globalThis as unknown as Record<string, new (url: string) => unknown>)[api];
  expect(() => new (Api as new (url: string) => unknown)('ws://127.0.0.1:9/')).toThrow(
    `the tests make no request: ${api}`,
  );
});
