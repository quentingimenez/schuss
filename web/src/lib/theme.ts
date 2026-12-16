// The appearance of the app: one of the four palettes of design/dist/schuss-theme.css, two themes
// in light and dark. Givre and the scheme of the device by default; a stored preference wins, field
// by field.

export const THEMES = ['givre', 'poudreuse'] as const;
export type Theme = (typeof THEMES)[number];

export const SCHEMES = ['light', 'dark'] as const;
export type Scheme = (typeof SCHEMES)[number];

export interface Appearance {
  readonly theme: Theme;
  readonly scheme: Scheme;
}

// Where the app keeps the preference, as JSON: `{"theme": "poudreuse", "scheme": "dark"}`.
export const STORAGE_KEY = 'schuss.appearance';

// The appearance for the text of the storage (null when nothing is stored) and the scheme of the
// device. The storage holds what any version of the app, or the user, wrote: a field that does not
// name a palette is ignored, and so is anything that is not a JSON object.
export function appearance(stored: string | null, deviceDark: boolean): Appearance {
  const preference = parsed(stored);
  return {
    theme: THEMES.find((theme) => theme === preference.theme) ?? 'givre',
    scheme:
      SCHEMES.find((scheme) => scheme === preference.scheme) ?? (deviceDark ? 'dark' : 'light'),
  };
}

// The fields of the stored JSON. `Object` wraps a value that is not an object, whose fields are then
// undefined; null, nothing stored, parses as JSON null.
function parsed(stored: string | null): Partial<Record<string, unknown>> {
  try {
    return Object(JSON.parse(String(stored))) as Partial<Record<string, unknown>>;
  } catch {
    return {};
  }
}

// Sets the appearance on the root element, where the theme of design/dist reads it.
export function apply(root: HTMLElement, { theme, scheme }: Appearance): void {
  root.setAttribute('data-theme', theme);
  root.setAttribute('data-scheme', scheme);
}

// The query of the scheme of the device, for matchMedia, which jsdom does not have.
// Stryker disable next-line StringLiteral: the end-to-end tests emulate a dark device, read by it
export const DEVICE_DARK = '(prefers-color-scheme: dark)';

// The scheme of the device, as `matchMedia(DEVICE_DARK)` gives it.
export interface DeviceScheme {
  readonly matches: boolean;
  addEventListener(type: 'change', listener: () => void): void;
  removeEventListener(type: 'change', listener: () => void): void;
}

// Applies the appearance now and each time the device changes its scheme; returns what stops it.
// `read` gives the text of the storage; a storage that the browser refuses reads as nothing stored.
export function follow(root: HTMLElement, read: () => string | null, device: DeviceScheme) {
  const update = () => {
    let stored: string | null = null;
    try {
      stored = read();
    } catch {
      // Private browsing or a sandbox: the default appearance.
    }
    apply(root, appearance(stored, device.matches));
  };
  update();
  device.addEventListener('change', update);
  return () => {
    device.removeEventListener('change', update);
  };
}
