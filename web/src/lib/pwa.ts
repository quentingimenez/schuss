// The app installs as a PWA: its manifest and its icon, which the build (vite.config.ts) writes from
// the texts and the theme, and the service worker that keeps the shell for offline use
// (lib/offline.ts, src/sw.ts).

// The colours of the manifest and of the icon: those of the default palette, Givre light.
export interface Palette {
  readonly bg: string;
  readonly accent: string;
  readonly onAccent: string;
}

// The selectors of Givre, the default theme, in the CSS of the theme, for a root whose scheme the
// app sets, as it always does.
export const GIVRE = { light: ':root', dark: ':root[data-scheme="dark"]' } as const;

// The declarations of the blocks of `selector` in `css`, out of its comments.
function declarations(css: string, selector: string): string {
  return [...css.replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/([^{}]*)\{([^{}]*)\}/g)]
    .filter(([, found]) => String(found).trim() === selector)
    .map(([, , body]) => String(body))
    .join(';');
}

// The colours of the blocks of `selector` in the CSS of the theme (design/dist/schuss-theme.css).
export function palette(css: string, selector: string): Palette {
  const body = declarations(css, selector);
  const token = (name: string) => {
    const value = new RegExp(`--schuss-${name}:([^;]+)`).exec(body)?.[1];
    if (value === undefined) throw new Error(`design/dist has no --schuss-${name} in ${selector}`);
    return value.trim();
  };
  return { bg: token('bg'), accent: token('accent'), onAccent: token('on-accent') };
}

// The web manifest: the app opens on its own, at its root, in the language of its texts.
export function manifest(name: string, lang: string, { bg }: Palette) {
  return {
    name,
    short_name: name,
    lang,
    start_url: '/',
    scope: '/',
    display: 'standalone',
    background_color: bg,
    theme_color: bg,
    icons: [{ src: '/icon.svg', sizes: 'any', type: 'image/svg+xml' }],
  };
}

// A placeholder icon, until the design lane gives the icons of the app (task #29): a peak in the
// colour on the accent, over a square of the accent.
export function icon({ accent, onAccent }: Palette): string {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><rect width="512" height="512" fill="${accent}"/><path d="M64 416 224 128l80 144 48-64 96 208z" fill="${onAccent}"/></svg>`;
}

// What the build writes of the PWA, from the CSS of the theme, the name of the app and the language
// of its texts: the manifest and the icon in Givre light, and the colour of the bar of the browser
// in each scheme of the device.
export function assets(css: string, name: string, lang: string) {
  const light = palette(css, GIVRE.light);
  const dark = palette(css, GIVRE.dark);
  return {
    manifest: JSON.stringify(manifest(name, lang, light)),
    icon: icon(light),
    themeColours: [
      { media: '(prefers-color-scheme: light)', content: light.bg },
      { media: '(prefers-color-scheme: dark)', content: dark.bg },
    ],
  };
}

// Where the build puts the service worker: at the root, so that it serves the whole app.
export const SERVICE_WORKER = '/sw.js';

// Registers the service worker. Without it, when the browser refuses it or the page is not secure
// (no `navigator.serviceWorker`), the app works online only.
export async function register(
  workers: { register(url: string): Promise<unknown> } | undefined,
): Promise<void> {
  await workers?.register(SERVICE_WORKER).catch(() => undefined);
}
