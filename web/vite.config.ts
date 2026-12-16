import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { defineConfig, type Plugin } from 'vite';
import { configDefaults } from 'vitest/config';

import { shellOf, written } from './src/lib/offline.ts';
import { assets } from './src/lib/pwa.ts';
import { LOCALE, text } from './src/lib/strings.ts';

// The PWA (src/lib/pwa.ts, src/lib/offline.ts): the manifest, its icon and the colours of the bar
// of the browser, from the texts and the theme of the contracts, and the service worker src/sw.ts
// as /sw.js, a classic script, into which the shell is written: every file of the build, and their
// version.
function pwa(): Plugin {
  const theme = readFileSync(
    resolve(import.meta.dirname, '../design/dist/schuss-theme.css'),
    'utf8',
  );
  const made = assets(theme, text('app.name'), LOCALE);
  return {
    name: 'schuss-pwa',
    apply: 'build',
    enforce: 'post',
    buildStart() {
      const sw = resolve(import.meta.dirname, 'src/sw.ts');
      this.emitFile({ type: 'chunk', id: sw, fileName: 'sw.js' });
      this.emitFile({ type: 'asset', fileName: 'manifest.webmanifest', source: made.manifest });
      this.emitFile({ type: 'asset', fileName: 'icon.svg', source: made.icon });
    },
    transformIndexHtml: () =>
      made.themeColours.map((colour) => ({
        tag: 'meta',
        attrs: { name: 'theme-color', ...colour },
        injectTo: 'head',
      })),
    async generateBundle(_, bundle) {
      const worker = bundle['sw.js'];
      if (worker?.type !== 'chunk') throw new Error('the build has no sw.js');
      const files = Object.values(bundle)
        .filter((file) => file !== worker)
        .map((file) => ({
          name: file.fileName,
          content: file.type === 'chunk' ? file.code : file.source,
        }));
      worker.code = written(worker.code, await shellOf(files));
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), pwa()],
  // The contracts that the app reads at build time, outside web/: the texts and the theme.
  server: { fs: { allow: ['.', '../strings', '../design/dist'] } },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.{ts,tsx}', 'tests/**/*.test.ts', 'scripts/**/*.test.mjs'],
    // Stryker instruments src/ in place: the rules of the lane would read its instrumentation rather
    // than the code as written, and they kill no mutant. Every plain run of the tests has them.
    exclude: [
      ...configDefaults.exclude,
      ...(process.env.STRYKER_MUTATOR_WORKER === undefined ? [] : ['tests/lane.test.ts']),
    ],
    setupFiles: ['./src/test/setup.ts'],
  },
});
