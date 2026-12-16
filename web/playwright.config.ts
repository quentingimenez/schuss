import { defineConfig, devices } from '@playwright/test';

// The end-to-end tests run against the built app, served by `vite preview` on the loopback;
// e2e/fixtures.ts refuses any request to another origin. `npm run e2e` (scripts/e2e.mjs) builds the
// app first and gives the port, free for this run, to every worker: a port taken by another server
// fails the run instead of testing that server.
const PORT = Number(process.env.E2E_PORT);
if (!Number.isInteger(PORT) || PORT <= 0) {
  throw new Error('E2E_PORT is not a port: run the end-to-end tests with `npm run e2e`');
}
const ORIGIN = `http://127.0.0.1:${String(PORT)}`;

export default defineConfig({
  testDir: './e2e',
  forbidOnly: true,
  retries: 0,
  reporter: [['list'], ['html', { open: 'never', outputFolder: 'playwright-report' }]],
  use: { baseURL: ORIGIN, locale: 'fr-FR', trace: 'retain-on-failure' },
  projects: [
    { name: 'desktop', use: { ...devices['Desktop Chrome'] } },
    { name: 'mobile', use: { ...devices['Pixel 7'] } },
  ],
  webServer: {
    command: `vite preview --host 127.0.0.1 --port ${String(PORT)} --strictPort`,
    url: ORIGIN,
    reuseExistingServer: false,
    timeout: 30_000,
  },
});
