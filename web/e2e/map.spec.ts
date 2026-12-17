import AxeBuilder from '@axe-core/playwright';
import type { Page } from '@playwright/test';

import { STORAGE_KEY, type Appearance } from '../src/lib/theme';
import { TEXTS, colour, expect, rgb, test } from './fixtures';

// The map, once MapLibre has drawn it: the status that says it is loading is gone.
async function drawn(page: Page) {
  await expect(page.getByRole('status')).toHaveCount(0);
  return page.getByRole('region', { name: TEXTS['map.title'] ?? '' });
}

// The colour of the middle of the screen, as the screen shows it: the browser decodes a screenshot
// of that one point.
async function middle(page: Page): Promise<string> {
  const { width, height } = page.viewportSize() ?? { width: 0, height: 0 };
  const clip = { x: Math.floor(width / 2), y: Math.floor(height / 2), width: 1, height: 1 };
  const png = (await page.screenshot({ clip })).toString('base64');
  return page.evaluate(async (data) => {
    const image = new Image();
    image.src = `data:image/png;base64,${data}`;
    await image.decode();
    const context = document.createElement('canvas').getContext('2d');
    context?.drawImage(image, 0, 0);
    const [r, g, b] = context?.getImageData(0, 0, 1, 1).data ?? [];
    return `rgb(${String(r)}, ${String(g)}, ${String(b)})`;
  }, png);
}

for (const scheme of ['light', 'dark'] as const) {
  test(`the map fills the screen in Givre ${scheme} on a ${scheme} device, with its sources`, async ({
    page,
  }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.goto('/');
    // MapLibre sizes its canvas in pixels of the device: up to one pixel of the page off.
    const box = await (await drawn(page)).boundingBox();
    const screen = page.viewportSize();
    for (const side of ['x', 'y'] as const) expect(box?.[side]).toBe(0);
    for (const side of ['width', 'height'] as const) {
      expect(Math.abs((box?.[side] ?? 0) - (screen?.[side] ?? 0))).toBeLessThan(1);
    }
    await expect.poll(() => middle(page)).toBe(colour({ theme: 'givre', scheme }, 'map-base'));
    const sources = page.getByRole('link', { name: TEXTS['map.attribution'] ?? '' });
    await expect(sources).toHaveAttribute('href', 'https://www.openstreetmap.org/copyright');
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  });
}

test('the map follows the device when its scheme changes', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto('/');
  await drawn(page);
  await page.emulateMedia({ colorScheme: 'dark' });
  const dark: Appearance = { theme: 'givre', scheme: 'dark' };
  await expect.poll(() => middle(page)).toBe(colour(dark, 'map-base'));
});

test('the map takes a stored palette', async ({ page }) => {
  await page.addInitScript(
    ({ key, value }) => {
      localStorage.setItem(key, value);
    },
    { key: STORAGE_KEY, value: JSON.stringify({ theme: 'poudreuse', scheme: 'dark' }) },
  );
  await page.goto('/');
  await drawn(page);
  const poudreuse: Appearance = { theme: 'poudreuse', scheme: 'dark' };
  await expect.poll(() => middle(page)).toBe(colour(poudreuse, 'map-base'));
});

test('without WebGL 2, a message of the contract replaces the map', async ({ page }) => {
  // What the page asks for itself: the requests of its service worker are not the page's.
  const asked: string[] = [];
  page.on('request', (request) => asked.push(new URL(request.url()).pathname));
  // A browser without WebGL 2: a canvas gives no such context.
  await page.addInitScript(() => {
    const canvas = HTMLCanvasElement.prototype;
    const getContext = Reflect.get(canvas, 'getContext') as (...args: unknown[]) => unknown;
    Reflect.set(canvas, 'getContext', function (this: HTMLCanvasElement, ...args: unknown[]) {
      return args[0] === 'webgl2' ? null : Reflect.apply(getContext, this, args);
    });
  });
  await page.goto('/');
  await expect(page.getByRole('alert')).toHaveText(TEXTS['map.unavailable'] ?? '');
  await expect(page.locator('canvas')).toHaveCount(0);
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  // The page never loads MapLibre, which it cannot use: its chunk, apart from the shell.
  expect(asked.some((path) => path.startsWith('/assets/'))).toBe(true);
  expect(asked.filter((path) => /^\/assets\/maplibre-gl-(?!worker)/.test(path))).toEqual([]);
});

test('the map shows a hand to move it, and with shift a box to zoom in the colours of the theme', async ({
  page,
}) => {
  await page.goto('/');
  await drawn(page);
  const canvas = page.locator('.maplibregl-canvas-container');
  await expect(canvas).toHaveCSS('cursor', 'grab');
  const { width, height } = page.viewportSize() ?? { width: 0, height: 0 };
  await page.keyboard.down('Shift');
  await page.mouse.move(width / 4, height / 4);
  await page.mouse.down();
  await page.mouse.move(width / 2, height / 2, { steps: 5 });
  const box = page.locator('.maplibregl-boxzoom');
  const givre: Appearance = { theme: 'givre', scheme: 'light' };
  await expect(box).toHaveCSS('position', 'absolute');
  await expect(box).toHaveCSS('border-top-style', 'dotted');
  await expect(box).toHaveCSS('border-top-color', colour(givre, 'text'));
  await expect(box).toHaveCSS('background-color', colour(givre, 'card'));
  const { width: wide = 0 } = (await box.boundingBox()) ?? {};
  expect(wide).toBeGreaterThan(width / 8);
  await page.mouse.up();
  await page.keyboard.up('Shift');
});

test('when MapLibre is refused WebGL 2 after the probe, the message replaces the map', async ({
  page,
}) => {
  // A browser that gives WebGL 2 to the probe of the app, then refuses it to MapLibre, which asks
  // with options of its own.
  await page.addInitScript(() => {
    const canvas = HTMLCanvasElement.prototype;
    const getContext = Reflect.get(canvas, 'getContext') as (...args: unknown[]) => unknown;
    let given = false;
    Reflect.set(canvas, 'getContext', function (this: HTMLCanvasElement, ...args: unknown[]) {
      if (args[0] !== 'webgl2') return Reflect.apply(getContext, this, args);
      if (given) return null;
      given = true;
      return Reflect.apply(getContext, this, args);
    });
  });
  await page.goto('/');
  await expect(page.getByRole('alert')).toHaveText(TEXTS['map.unavailable'] ?? '');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(TEXTS['app.name'] ?? '');
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
});

test.describe('without the chunk of MapLibre', () => {
  // The chunk of MapLibre, not its worker.
  const chunk = /\/assets\/maplibre-gl-(?!worker)[^/]+\.js$/;
  test.use({ lost: chunk });

  test('when MapLibre cannot be loaded, a message of the contract says so', async ({
    page,
    context,
  }) => {
    // The network loses the chunk of MapLibre: the page, and its service worker, never get it.
    await context.route(chunk, (route) => route.abort());
    const failed: string[] = [];
    page.on('requestfailed', (request) => failed.push(request.url()));
    await page.goto('/');
    await expect(page.getByRole('alert')).toHaveText(TEXTS['map.failed'] ?? '');
    await expect(page.getByRole('status')).toHaveCount(0);
    await expect(page.locator('canvas')).toHaveCount(0);
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    expect(failed).toHaveLength(1);
    expect(failed[0]).toMatch(chunk);
  });
});

test('the app opens offline after a first visit', async ({ page, context }) => {
  await page.goto('/');
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready;
  });
  await context.setOffline(true);
  await page.reload();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(TEXTS['app.name'] ?? '');
  await drawn(page);
  const givre: Appearance = { theme: 'givre', scheme: 'light' };
  await expect.poll(() => middle(page)).toBe(colour(givre, 'map-base'));
});

test('the app installs, under its name, in the colours of the theme', async ({ page }) => {
  await page.goto('/');
  const manifest = (await (await page.request.get('/manifest.webmanifest')).json()) as Record<
    string,
    string
  >;
  expect(manifest.name).toBe(TEXTS['app.name']);
  const givre: Appearance = { theme: 'givre', scheme: 'light' };
  expect(rgb(manifest.background_color ?? '')).toBe(colour(givre, 'bg'));
  expect(rgb(manifest.theme_color ?? '')).toBe(colour(givre, 'bg'));
  // Its icon, in the accent of Givre light; the bar of the browser, in the background of Givre.
  const icon = await (await page.request.get('/icon.svg')).text();
  const fills = [...icon.matchAll(/fill="(#[\da-f]{6})"/g)].map(([, fill = '']) => rgb(fill));
  expect(fills).toEqual([colour(givre, 'accent'), colour(givre, 'on-accent')]);
  for (const scheme of ['light', 'dark'] as const) {
    const bar = page.locator(`meta[name="theme-color"][media="(prefers-color-scheme: ${scheme})"]`);
    expect(rgb((await bar.getAttribute('content')) ?? '')).toBe(
      colour({ theme: 'givre', scheme }, 'bg'),
    );
  }
  const devtools = await page.context().newCDPSession(page);
  const { installabilityErrors } = await devtools.send('Page.getInstallabilityErrors');
  expect(installabilityErrors).toEqual([]);
});
