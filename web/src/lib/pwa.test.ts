import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, test, vi } from 'vitest';

import { SERVICE_WORKER, icon, manifest, palette, register } from './pwa';

const THEME = readFileSync(
  resolve(import.meta.dirname, '../../../design/dist/schuss-theme.css'),
  'utf8',
);

describe('palette', () => {
  test('reads the default palette, the first that the theme declares', () => {
    const css = `:root { --schuss-font-text: "Archivo"; }
      :root { --schuss-bg: snow-of-givre; --schuss-accent:  ice ; --schuss-on-accent: night; }
      :root[data-scheme="dark"] { --schuss-bg: night; --schuss-accent: glow; --schuss-on-accent: deep; }`;
    expect(palette(css)).toEqual({ bg: 'snow-of-givre', accent: 'ice', onAccent: 'night' });
  });

  test('reads every colour that it needs in the theme of design/dist', () => {
    const { bg, accent, onAccent } = palette(THEME);
    expect([bg, accent, onAccent].every((value) => value.startsWith('#'))).toBe(true);
  });

  test('fails on a theme that lacks a colour, naming it', () => {
    expect(() => palette(':root { --schuss-bg: a; --schuss-accent: b; }')).toThrow(
      'design/dist has no --schuss-on-accent',
    );
  });
});

const COLOURS = { bg: 'the background', accent: 'the accent', onAccent: 'on the accent' };

describe('manifest', () => {
  test('names the app, opens it on its own at the root, in the colours of the theme', () => {
    expect(manifest('Schuss', COLOURS)).toEqual({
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
