// @vitest-environment node
// The build ships the PWA: its manifest and icon, and /sw.js, a classic script that keeps every file
// of the shell, in a version that changes with any of them.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { Script } from 'node:vm';
import { build, type Plugin } from 'vite';
import { expect, test } from 'vitest';

import { WEB } from './rules';

const TEXTS = JSON.parse(readFileSync(resolve(WEB, '../strings/fr.json'), 'utf8')) as Record<
  string,
  string
>;

interface File {
  fileName: string;
  type: 'chunk' | 'asset';
  code?: string;
  source?: string | Uint8Array;
}

// The files of the build, with `plugins` added.
async function shipped(...plugins: Plugin[]): Promise<File[]> {
  const built = await build({
    root: WEB,
    configFile: resolve(WEB, 'vite.config.ts'),
    logLevel: 'silent',
    build: { write: false },
    plugins,
  });
  return ([built].flat() as { output: File[] }[]).flatMap(({ output }) => output);
}

// The build without a probe, made once for the tests that read it.
let plain: Promise<File[]> | undefined;
const built = () => (plain ??= shipped());

// The shell that the worker keeps, as the build wrote it into the worker.
function shell(files: File[]): { version: string; files: string[] } {
  const code = files.find(({ fileName }) => fileName === 'sw.js')?.code ?? '';
  const found = /\{"version":"\w+","files":\[[^\]]*\]\}/.exec(code)?.[0];
  if (found === undefined) throw new Error(`sw.js holds no shell: ${code.slice(0, 200)}`);
  return JSON.parse(found) as { version: string; files: string[] };
}

test(
  'the worker is a classic script that keeps every file of the build but itself',
  { timeout: 60_000 },
  async () => {
    const files = await built();
    const names = files.map(({ fileName }) => fileName);
    expect(names).toEqual(
      expect.arrayContaining(['index.html', 'sw.js', 'manifest.webmanifest', 'icon.svg']),
    );
    expect(names.some((name) => /^assets\/maplibre-gl-worker-[\w-]+\.mjs$/.test(name))).toBe(true);
    const worker = files.find(({ fileName }) => fileName === 'sw.js')?.code ?? '';
    expect(() => new Script(worker)).not.toThrow();
    expect(worker).not.toContain('__SCHUSS_SHELL__');
    const kept = shell(files).files;
    expect(kept).toContain('/');
    expect(kept).not.toContain('/sw.js');
    expect(kept).not.toContain('/index.html');
    for (const name of names.filter((name) => !['sw.js', 'index.html'].includes(name))) {
      expect(kept).toContain(`/${name}`);
    }
  },
);

test(
  'the version of the shell changes when one of its files changes',
  { timeout: 60_000 },
  async () => {
    const before = shell(await built()).version;
    const changed: Plugin = {
      name: 'probe',
      transformIndexHtml: (html) => `${html}<!-- probe -->`,
    };
    expect(shell(await shipped(changed)).version).not.toBe(before);
  },
);

test(
  'the manifest names the app with the text of the contract, and its icon is an image',
  { timeout: 60_000 },
  async () => {
    const files = await built();
    const source = (name: string) =>
      String(files.find(({ fileName }) => fileName === name)?.source);
    const manifest = JSON.parse(source('manifest.webmanifest')) as {
      name: string;
      icons: { src: string }[];
    };
    expect(manifest.name).toBe(TEXTS['app.name']);
    expect(manifest.icons.map(({ src }) => src)).toEqual(['/icon.svg']);
    expect(source('icon.svg')).toMatch(/^<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg"/);
    const page = source('index.html');
    expect(page).toContain('<link rel="manifest" href="/manifest.webmanifest"');
    expect(page).toContain('<link rel="icon" href="/icon.svg"');
  },
);
