// The service worker of the app (src/sw.ts): it keeps the shell, every file of the build, in a cache
// of its version, so that the app opens offline after a first visit. The build gives it the shell.

// The files of the shell, as URLs from the root, and their version, which changes with any of them.
export interface Shell {
  readonly version: string;
  readonly files: readonly string[];
}

// The cache of a version of the shell is this prefix and the version.
export const PREFIX = 'schuss-shell-';

// The URLs of the shell, from the files of the build: index.html is the page of the app, at the root.
// The worker itself and the source maps are left out.
export function precache(files: readonly string[]): string[] {
  return files
    .filter((file) => file !== 'sw.js' && !file.endsWith('.map'))
    .map((file) => (file === 'index.html' ? '/' : `/${file}`));
}

interface Extendable extends Event {
  waitUntil(promise: Promise<unknown>): void;
}

interface Fetching extends Extendable {
  readonly request: Request;
  respondWith(response: Promise<Response>): void;
}

// What the worker uses of its global scope.
export interface Scope {
  readonly location: { readonly origin: string };
  readonly caches: CacheStorage;
  fetch(request: Request): Promise<Response>;
  addEventListener(type: 'install' | 'activate', listener: (event: Extendable) => void): void;
  addEventListener(type: 'fetch', listener: (event: Fetching) => void): void;
}

// Serves the shell from `scope`: keeps it when the worker installs, deletes the shells of the other
// versions when it activates, then answers each read of the origin from it, a page of the app with
// the root. The rest goes to the network, or is left to the browser. The files of the shell never
// change under their name: a header that the server says they vary on (`Vary: Origin`, which the
// scripts of the page send and the install did not) does not count.
export function serve(scope: Scope, { version, files }: Shell): void {
  const cacheName = PREFIX + version;
  scope.addEventListener('install', (event) => {
    event.waitUntil(scope.caches.open(cacheName).then((cache) => cache.addAll([...files])));
  });
  scope.addEventListener('activate', (event) => {
    const old = (name: string) => name.startsWith(PREFIX) && name !== cacheName;
    event.waitUntil(
      scope.caches
        .keys()
        .then((names) => Promise.all(names.filter(old).map((name) => scope.caches.delete(name)))),
    );
  });
  scope.addEventListener('fetch', (event) => {
    const { request } = event;
    if (request.method !== 'GET' || new URL(request.url).origin !== scope.location.origin) return;
    const key = request.mode === 'navigate' ? '/' : request;
    event.respondWith(
      scope.caches
        .match(key, { cacheName, ignoreVary: true })
        .then((kept) => kept ?? scope.fetch(request)),
    );
  });
}
