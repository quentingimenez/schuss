// @vitest-environment node
// The worker runs without a page: Node gives it the same Request, Response and Web Crypto.
import { describe, expect, test, vi } from 'vitest';

import {
  PLACEHOLDER,
  PREFIX,
  type Scope,
  hex,
  precache,
  serve,
  shellOf,
  version,
  written,
} from './offline';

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

describe('hex', () => {
  test('writes each byte as two digits, the low ones too', () => {
    expect(hex(new Uint8Array([0x00, 0x0a, 0xa0, 0xff]))).toBe('000aa0ff');
    expect(hex(new Uint8Array([]))).toBe('');
  });
});

const BUILD = [
  { name: 'index.html', content: '<!doctype html>' },
  { name: 'assets/index-a1.js', content: 'console.log(1)' },
  { name: 'icon.svg', content: new TextEncoder().encode('<svg/>') },
];

describe('version', () => {
  test('is sixteen hexadecimal digits, the same for the same files in any order', async () => {
    const first = await version(BUILD);
    expect(first).toMatch(/^[\da-f]{16}$/);
    expect(await version([...BUILD].reverse())).toBe(first);
  });

  test('changes with the content or the name of any file', async () => {
    const first = await version(BUILD);
    const [page, script, icon] = BUILD;
    if (page === undefined || script === undefined || icon === undefined) throw new Error('BUILD');
    expect(await version([page, { ...script, content: 'console.log(2)' }, icon])).not.toBe(first);
    expect(await version([page, { ...script, name: 'assets/index-b2.js' }, icon])).not.toBe(first);
    expect(await version([page, script])).not.toBe(first);
  });

  test('reads a text as its bytes in UTF-8', async () => {
    const text = [{ name: 'a.txt', content: 'piste é' }];
    const bytes = [{ name: 'a.txt', content: new TextEncoder().encode('piste é') }];
    expect(await version(bytes)).toBe(await version(text));
  });
});

describe('shellOf', () => {
  test('keeps the files of the build under the version of their contents', async () => {
    expect(await shellOf(BUILD)).toEqual({
      version: await version(BUILD),
      files: ['/', '/assets/index-a1.js', '/icon.svg'],
    });
  });
});

describe('written', () => {
  const shell = { version: '0123456789abcdef', files: ['/', '/assets/a$&b.js'] };

  test('writes the shell into the worker, in place of its placeholder', () => {
    const worker = `serve(self,${PLACEHOLDER});`;
    expect(written(worker, shell)).toBe(`serve(self,${JSON.stringify(shell)});`);
    expect(PLACEHOLDER).toBe('__SCHUSS_SHELL__');
  });

  test('fails on a worker without the placeholder, which would keep nothing', () => {
    expect(() => written('serve(self,shell);', shell)).toThrow(`the worker has no ${PLACEHOLDER}`);
  });
});

// The caches of a browser, by name, each one from its URLs to their responses. Without a cache name,
// match() looks in all of them, as a browser does. As `vite preview` says, every response varies on
// Origin, which a request of the page (an object here) sends and the install did not: such a request
// matches only when Vary is ignored. What addAll() fetched, and how, is in `fetched`.
class Caches {
  readonly stores = new Map<string, Map<string, string>>();
  readonly fetched: { url: string; cache: RequestCache }[] = [];
  open(name: string) {
    const store = this.stores.get(name) ?? new Map<string, string>();
    this.stores.set(name, store);
    return Promise.resolve({
      addAll: (requests: (string | Request)[]) => {
        for (const request of requests) {
          const { url, cache } =
            typeof request === 'string' ? new Request(new URL(request, WORKER)) : request;
          this.fetched.push({ url, cache });
          store.set(url, `cached ${new URL(url).pathname}`);
        }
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

  test('fetches the shell from the server, never from the HTTP cache of the browser', async () => {
    const { caches, send } = worker('v2', ['/', '/manifest.webmanifest']);
    await send('install');
    expect(caches.fetched).toEqual([
      { url: `${ORIGIN}/`, cache: 'reload' },
      { url: `${ORIGIN}/manifest.webmanifest`, cache: 'reload' },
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
