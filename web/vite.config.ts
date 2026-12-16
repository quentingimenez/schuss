import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { defineConfig, type Plugin } from 'vite';
import { configDefaults } from 'vitest/config';

import { precache } from './src/lib/offline.ts';
import { icon, manifest, palette } from './src/lib/pwa.ts';
import { text } from './src/lib/strings.ts';

// The PWA (src/lib/pwa.ts, src/lib/offline.ts): the manifest and its icon, from the texts and the
// theme of the contracts, and the service worker src/sw.ts as /sw.js, a classic script, into which
// the shell is written: every file of the build, and a version made of their contents.
function pwa(): Plugin {
  return {
    name: 'schuss-pwa',
    apply: 'build',
    enforce: 'post',
    buildStart() {
      const sw = resolve(import.meta.dirname, 'src/sw.ts');
      this.emitFile({ type: 'chunk', id: sw, fileName: 'sw.js' });
      const theme = palette(
        readFileSync(resolve(import.meta.dirname, '../design/dist/schuss-theme.css'), 'utf8'),
      );
      const source = JSON.stringify(manifest(text('app.name'), theme));
      this.emitFile({ type: 'asset', fileName: 'manifest.webmanifest', source });
      this.emitFile({ type: 'asset', fileName: 'icon.svg', source: icon(theme) });
    },
    generateBundle(_, bundle) {
      const worker = bundle['sw.js'];
      if (worker?.type !== 'chunk') throw new Error('the build has no sw.js');
      const files = Object.values(bundle).filter((file) => file !== worker);
      const version = createHash('sha256');
      for (const file of files) version.update(file.type === 'chunk' ? file.code : file.source);
      const shell = {
        version: version.digest('hex').slice(0, 16),
        files: precache(files.map((file) => file.fileName)),
      };
      worker.code = worker.code.replace('__SCHUSS_SHELL__', JSON.stringify(shell));
    },
  };
}

export default defineConfig({
  plugins: [react(), tailwindcss(), pwa()],
  // The contracts that the app reads at build time, outside web/: the texts and the theme.
  server: { fs: { allow: ['.', '../strings', '../design/dist'] } },
  // MapLibre GL JS alone is a chunk of a megabyte.
  build: { chunkSizeWarningLimit: 1500 },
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
