// The service worker of the app, which the build ships as /sw.js (vite.config.ts): the build writes
// the shell, its files and their version, in place of __SCHUSS_SHELL__.
import { type Shell, serve } from './lib/offline';

declare const __SCHUSS_SHELL__: Shell;

// The entry of the worker, which no unit test loads: without this call, the app does not open
// offline, which the end-to-end tests check (e2e/map.spec.ts), as they cover main.tsx.
// Stryker disable next-line CallExpression: an entry point, covered end to end
serve(self, __SCHUSS_SHELL__);
