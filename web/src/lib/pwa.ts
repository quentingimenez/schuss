// The app installs as a PWA: its manifest and its icon, which the build (vite.config.ts) writes from
// the texts and the theme, and the service worker that keeps the shell for offline use
// (lib/offline.ts, src/sw.ts).

// The colours of the manifest and of the icon: those of the default palette, Givre light.
export interface Palette {
  readonly bg: string;
  readonly accent: string;
  readonly onAccent: string;
}

// The default palette in the CSS of the theme (design/dist/schuss-theme.css), whose first block of
// colours is Givre light.
export function palette(css: string): Palette {
  const token = (name: string) => {
    const value = new RegExp(`--schuss-${name}:([^;]+);`).exec(css)?.[1];
    if (value === undefined) throw new Error(`design/dist has no --schuss-${name}`);
    return value.trim();
  };
  return { bg: token('bg'), accent: token('accent'), onAccent: token('on-accent') };
}

// The web manifest: the app opens on its own, at its root.
export function manifest(name: string, { bg }: Palette) {
  return {
    name,
    short_name: name,
    lang: 'fr',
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

// Where the build puts the service worker: at the root, so that it serves the whole app.
export const SERVICE_WORKER = '/sw.js';

// Registers the service worker. Without it, when the browser refuses it or the page is not secure
// (no `navigator.serviceWorker`), the app works online only.
export async function register(
  workers: { register(url: string): Promise<unknown> } | undefined,
): Promise<void> {
  await workers?.register(SERVICE_WORKER).catch(() => undefined);
}
