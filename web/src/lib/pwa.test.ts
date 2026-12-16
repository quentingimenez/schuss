import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { afterEach, describe, expect, test, vi } from 'vitest';

import { GIVRE, SERVICE_WORKER, assets, icon, manifest, palette, register } from './pwa';

const THEME = readFileSync(
  resolve(import.meta.dirname, '../../../design/dist/schuss-theme.css'),
  'utf8',
);

// The colours of Givre that a page shows with the theme of design/dist, as jsdom cascades it, light
// or dark: the root as theme.ts sets it.
function cascaded(scheme: 'light' | 'dark') {
  const sheet = document.createElement('style');
  sheet.textContent = THEME;
  document.head.replaceChildren(sheet);
  document.documentElement.setAttribute('data-scheme', scheme);
  const style = getComputedStyle(document.documentElement);
  const token = (name: string) => style.getPropertyValue(`--schuss-${name}`).trim();
  return { bg: token('bg'), accent: token('accent'), onAccent: token('on-accent') };
}

afterEach(() => {
  document.head.replaceChildren();
  document.documentElement.removeAttribute('data-scheme');
});

describe('palette', () => {
  test('reads the colours of the blocks of one selector, out of the comments', () => {
    const css = `/* :root { --schuss-bg: commented; } */
      :root { --schuss-font-text: "Archivo"; --schuss-bg: frost }
      :root { --schuss-accent:  ice ; --schuss-on-accent: night; }
      /* the dark palette */
      :root[data-scheme="dark"] { --schuss-bg: night; --schuss-accent: glow; --schuss-on-accent: deep; }
      @media (prefers-color-scheme: dark) { :root:not([data-scheme="light"]) { --schuss-bg: other; } }`;
    expect(palette(css, GIVRE.light)).toEqual({ bg: 'frost', accent: 'ice', onAccent: 'night' });
    expect(palette(css, GIVRE.dark)).toEqual({ bg: 'night', accent: 'glow', onAccent: 'deep' });
  });

  test('reads the colours of Givre, light and dark, that a page shows with the theme', () => {
    const light = cascaded('light');
    const dark = cascaded('dark');
    expect(light.bg).toMatch(/^#/);
    expect(dark.bg).not.toBe(light.bg);
    expect(palette(THEME, GIVRE.light)).toEqual(light);
    expect(palette(THEME, GIVRE.dark)).toEqual(dark);
  });

  test('fails on a theme that lacks a colour, naming it and its block', () => {
    expect(() => palette(':root { --schuss-bg: a; --schuss-accent: b; }', ':root')).toThrow(
      'design/dist has no --schuss-on-accent in :root',
    );
  });
});

const COLOURS = { bg: 'the background', accent: 'the accent', onAccent: 'on the accent' };

describe('manifest', () => {
  test('names the app in its language, opens it on its own at the root, in the colours of the theme', () => {
    expect(manifest('Schuss', 'fr', COLOURS)).toEqual({
      name: 'Schuss',
      short_name: 'Schuss',
      lang: 'fr',
      start_url: '/',
      scope: '/',
      display: 'standalone',
      background_color: 'the background',
      theme_color: 'the background',
      icons: [{ src: '/icon.svg', sizes: 'any', type: 'image/svg+xml' }],
    });
  });
});

describe('assets', () => {
  test('makes the manifest, the icon and the bar of the browser in the colours of Givre', () => {
    const light = cascaded('light');
    const dark = cascaded('dark');
    const made = assets(THEME, 'Schuss', 'fr');
    expect(JSON.parse(made.manifest)).toEqual(manifest('Schuss', 'fr', light));
    const svg = new DOMParser().parseFromString(made.icon, 'image/svg+xml');
    const fills = [...svg.documentElement.children].map((shape) => shape.getAttribute('fill'));
    expect(fills).toEqual([light.accent, light.onAccent]);
    expect(made.themeColours).toEqual([
      { media: '(prefers-color-scheme: light)', content: light.bg },
      { media: '(prefers-color-scheme: dark)', content: dark.bg },
    ]);
  });
});

describe('icon', () => {
  test('draws a shape of the colour on the accent over a square of the accent', () => {
    const svg = new DOMParser().parseFromString(icon(COLOURS), 'image/svg+xml');
    const [square, shape] = [...svg.documentElement.children];
    expect(svg.documentElement.getAttribute('viewBox')).toBe('0 0 512 512');
    expect(square?.getAttribute('width')).toBe('512');
    expect(square?.getAttribute('height')).toBe('512');
    expect(square?.getAttribute('fill')).toBe('the accent');
    expect(shape?.getAttribute('d')).toMatch(/^M/);
    expect(shape?.getAttribute('fill')).toBe('on the accent');
  });
});

describe('register', () => {
  test('registers the service worker of the shell, at the root of the app', async () => {
    const workers = { register: vi.fn(() => Promise.resolve()) };
    await register(workers);
    expect(workers.register).toHaveBeenCalledWith(SERVICE_WORKER);
    expect(SERVICE_WORKER).toBe('/sw.js');
  });

  test('leaves the app online only when the browser refuses the worker', async () => {
    const workers = { register: vi.fn(() => Promise.reject(new Error('refused'))) };
    await expect(register(workers)).resolves.toBeUndefined();
  });

  test('does nothing on a page that has no service workers, which is not secure', async () => {
    await expect(register(undefined)).resolves.toBeUndefined();
  });
});
