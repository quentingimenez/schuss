import { describe, expect, test, vi } from 'vitest';

import { PREFIX, type Scope, precache, serve } from './offline';

const ORIGIN = 'https://schuss.example';
// Where a relative URL of the worker leads: next to its script.
const WORKER = `${ORIGIN}/sw.js`;

describe('precache', () => {
  test('keeps every file of the build but the worker itself and the source maps', () => {
    expect(
      precache([
        'index.html',
        'assets/index-a1.js',
        'assets/index-a1.js.map',
        'assets/index-b2.css',
        'assets/maplibre-gl-worker-c3.mjs',
        'manifest.webmanifest',
        'icon.svg',
        'sw.js',
      ]),
    ).toEqual([
      '/',
      '/assets/index-a1.js',
      '/assets/index-b2.css',
      '/assets/maplibre-gl-worker-c3.mjs',
      '/manifest.webmanifest',
      '/icon.svg',
    ]);
  });

  test('keeps a file whose name only looks like the worker or the page', () => {
    expect(precache(['assets/sw.js', 'docs/index.html', 'map.json'])).toEqual([
      '/assets/sw.js',
      '/docs/index.html',
      '/map.json',
    ]);
  });
});

// The caches of a browser, by name, each one from its URLs to their responses. Without a cache name,
// match() looks in all of them, as a browser does. As `vite preview` says, every response varies on
// Origin, which a request of the page (an object here) sends and the install did not: such a request
// matches only when Vary is ignored.
class Caches {
  readonly stores = new Map<string, Map<string, string>>();
  open(name: string) {
    const store = this.stores.get(name) ?? new Map<string, string>();
    this.stores.set(name, store);
    return Promise.resolve({
      addAll: (urls: string[]) => {
        for (const url of urls) store.set(new URL(url, WORKER).href, `cached ${url}`);
        return Promise.resolve();
      },
    });
  }
  match(request: string | { url: string }, options?: { cacheName?: string; ignoreVary?: boolean }) {
    if (typeof request !== 'string' && options?.ignoreVary !== true) return Promise.resolve();
    const url = new URL(typeof request === 'string' ? request : request.url, WORKER).href;
    const stores = [...this.stores].filter(([name]) => (options?.cacheName ?? name) === name);
    const body = stores.map(([, store]) => store.get(url)).find((found) => found !== undefined);
    return Promise.resolve(body === undefined ? undefined : new Response(body));
  }
  keys() {
    return Promise.resolve([...this.stores.keys()]);
  }
  delete(name: string) {
    return Promise.resolve(this.stores.delete(name));
  }
}

// The scope of a service worker that serves the shell `files`, in version `version`.
function worker(version: string, files: string[], caches = new Caches()) {
  const scope = Object.assign(new EventTarget(), {
    location: { origin: ORIGIN },
    caches,
    fetch: vi.fn((request: { url: string }) =>
      Promise.resolve(new Response(`network ${request.url}`)),
    ),
  });
  serve(scope as unknown as Scope, { version, files });
  // Sends `type` to the worker; resolves to what it waited for, and to its response if it gave one.
  const send = async (type: string, fields: object = {}) => {
    const waited: Promise<unknown>[] = [];
    let response: Promise<Response> | undefined;
    const event = Object.assign(new Event(type), fields, {
      waitUntil: (promise: Promise<unknown>) => waited.push(promise),
      respondWith: (answer: Promise<Response>) => {
        response = answer;
      },
    });
    scope.dispatchEvent(event);
    await Promise.all(waited);
    return response === undefined ? undefined : (await response).text();
  };
  const get = (path: string, mode = 'no-cors', method = 'GET', origin = ORIGIN) =>
    send('fetch', { request: { url: `${origin}${path}`, mode, method } });
  return { scope, caches, send, get };
}

describe('serve', () => {
  test('keeps the shell in the cache of its version when it installs', async () => {
    const { caches, send } = worker('v2', ['/', '/assets/index.js']);
    await send('install');
    expect([...caches.stores.keys()]).toEqual([`${PREFIX}v2`]);
    expect([...(caches.stores.get(`${PREFIX}v2`)?.keys() ?? [])]).toEqual([
      `${ORIGIN}/`,
      `${ORIGIN}/assets/index.js`,
    ]);
  });

  test('deletes the shells of the other versions when it activates, and nothing else', async () => {
    const caches = new Caches();
    for (const name of [`${PREFIX}v1`, `${PREFIX}v2`, 'tiles', `v1${PREFIX}`])
      await caches.open(name);
    await worker('v2', [], caches).send('activate');
    expect([...caches.stores.keys()]).toEqual([`${PREFIX}v2`, 'tiles', `v1${PREFIX}`]);
  });

  test('answers from the shell, a page with the app, offline', async () => {
    const { send, get, scope } = worker('v1', ['/', '/assets/index.js']);
    await send('install');
    expect(await get('/assets/index.js')).toBe('cached /assets/index.js');
    expect(await get('/resort/val-cenis', 'navigate')).toBe('cached /');
    expect(scope.fetch).not.toHaveBeenCalled();
  });

  test('asks the network for what the shell does not have', async () => {
    const { send, get, scope } = worker('v1', ['/']);
    await send('install');
    expect(await get('/assets/other.js')).toBe(`network ${ORIGIN}/assets/other.js`);
    expect(scope.fetch).toHaveBeenCalledOnce();
  });

  test('leaves to the browser what is not a read of its own origin', async () => {
    const { send, get, scope } = worker('v1', ['/']);
    await send('install');
    expect(await get('/', 'no-cors', 'POST')).toBeUndefined();
    expect(await get('/', 'cors', 'GET', 'https://tiles.example')).toBeUndefined();
    expect(scope.fetch).not.toHaveBeenCalled();
  });

  test('reads only the shell of its own version', async () => {
    const caches = new Caches();
    await worker('v1', ['/assets/old.js'], caches).send('install');
    const { get } = worker('v2', [], caches);
    expect(await get('/assets/old.js')).toBe(`network ${ORIGIN}/assets/old.js`);
  });
});
