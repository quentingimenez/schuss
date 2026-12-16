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

// A file of the build, by its name, and its content.
export interface Built {
  readonly name: string;
  readonly content: string | Uint8Array;
}

// Bytes as hexadecimal digits, two to a byte.
export function hex(bytes: Uint8Array): string {
  return [...bytes].map((byte) => byte.toString(16).padStart(2, '0')).join('');
}

// The SHA-256 of a content, a text as its bytes in UTF-8, in hexadecimal.
async function digest(content: string | Uint8Array): Promise<string> {
  const bytes =
    typeof content === 'string' ? new TextEncoder().encode(content) : new Uint8Array(content);
  return hex(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)));
}

// The version of the files of a shell: a digest of their names and contents, whatever their order,
// so that two builds of the same sources give the same version.
export async function version(files: readonly Built[]): Promise<string> {
  const entries = await Promise.all(
    files.map(async ({ name, content }) => JSON.stringify([name, await digest(content)])),
  );
  return (await digest(JSON.stringify(entries.sort()))).slice(0, 16);
}

// The shell of the files of a build, the worker left out.
export async function shellOf(files: readonly Built[]): Promise<Shell> {
  return { version: await version(files), files: precache(files.map(({ name }) => name)) };
}

// What the build replaces in the worker with its shell (src/sw.ts).
export const PLACEHOLDER = '__SCHUSS_SHELL__';

// The code of the worker, its shell written in place of the placeholder.
export function written(worker: string, shell: Shell): string {
  if (!worker.includes(PLACEHOLDER)) throw new Error(`the worker has no ${PLACEHOLDER}`);
  return worker.replace(PLACEHOLDER, () => JSON.stringify(shell));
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
// the root. The rest goes to the network, or is left to the browser. The install fetches the shell
// from the server, never from the HTTP cache: the page, the manifest and the icon keep their name
// from one version to the next, and an old one would enter the cache of the new version. Each cache
// holds one build, whatever a server says that its files vary on (`Vary: Origin`, which the
// scripts of the page send and the install did not).
export function serve(scope: Scope, { version, files }: Shell): void {
  const cacheName = PREFIX + version;
  const fresh = (file: string) =>
    new Request(new URL(file, scope.location.origin), { cache: 'reload' });
  scope.addEventListener('install', (event) => {
    event.waitUntil(scope.caches.open(cacheName).then((cache) => cache.addAll(files.map(fresh))));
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
