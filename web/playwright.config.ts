import { defineConfig, devices } from '@playwright/test';

// The end-to-end tests run against the built app (`npm run build` first), served by `vite preview`
// on the loopback; e2e/fixtures.ts refuses any request to another origin. A port taken by another
// server fails the run instead of testing that server.
const ORIGIN = 'http://127.0.0.1:4180';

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
    command: 'vite preview --host 127.0.0.1 --port 4180 --strictPort',
    url: ORIGIN,
    reuseExistingServer: false,
    timeout: 30_000,
  },
});
