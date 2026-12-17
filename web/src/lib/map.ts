// The map of the app: MapLibre GL JS on the whole screen, in the palette that the page shows.
import type { MapOptions, StyleSpecification } from 'maplibre-gl';

import { type TextKey, text } from './strings';
import { type Appearance, SCHEMES, THEMES } from './theme';

// The states of the map, which the shell shows. Unsupported: the browser cannot draw it. Failed:
// MapLibre did not load.
export const STATES = {
  loading: 'loading',
  ready: 'ready',
  unsupported: 'unsupported',
  failed: 'failed',
} as const;
export type MapState = (typeof STATES)[keyof typeof STATES];

// The states in which the shell shows no map, and the text that it shows in its place: every state
// but loading and ready has one, which the type checks.
type Unshown = Exclude<MapState, typeof STATES.loading | typeof STATES.ready>;
const UNSHOWN: Record<Unshown, TextKey> = {
  [STATES.unsupported]: 'map.unavailable',
  [STATES.failed]: 'map.failed',
};
export const MESSAGES: Partial<Record<MapState, TextKey>> = UNSHOWN;

// What the shell asks of the map: open it in a container, hear its state; returns what removes it.
export type OpenMap = (container: HTMLElement, report: (state: MapState) => void) => () => void;

// What the app uses of a map of MapLibre, which `create` makes: a test gives its own.
export interface Drawn {
  on(type: 'load', listener: () => void): unknown;
  setStyle(style: StyleSpecification): unknown;
  remove(): void;
}

// What makes a map of MapLibre, once it has loaded (maplibre.ts).
export type Create = (options: MapOptions) => Drawn;

// The palette that the root shows, from the attributes that theme.ts sets on it.
export function shown(root: Element): Appearance {
  return {
    theme: THEMES.find((theme) => theme === root.getAttribute('data-theme')) ?? 'givre',
    scheme: SCHEMES.find((scheme) => scheme === root.getAttribute('data-scheme')) ?? 'light',
  };
}

// The style of the map in a palette. Until style/ gives the style that the three apps share, its
// background only, in `background`, the colour of the map in that palette.
export function mapStyle({ theme, scheme }: Appearance, background: string): StyleSpecification {
  return {
    version: 8,
    name: `schuss-${theme}-${scheme}`,
    sources: {},
    layers: [{ id: 'background', type: 'background', paint: { 'background-color': background } }],
  };
}

// Whether the browser can draw the map: MapLibre GL JS 6 needs WebGL 2. The probe gives its context
// back at once.
export function webgl2(page: Document): boolean {
  const context = page.createElement('canvas').getContext('webgl2');
  context?.getExtension('WEBGL_lose_context')?.loseContext();
  return context !== null;
}

// Draws the map in `container`, once `load` has loaded MapLibre: never when the browser has no
// WebGL 2, nor when it has been stopped in the meantime, which leaves its outcome unsaid. When the
// import of MapLibre fails (the network lost it), the map failed; when MapLibre refuses to draw,
// the browser cannot draw it.
export function showMap(
  container: HTMLElement,
  report: (state: MapState) => void,
  load: () => Promise<Create>,
): () => void {
  if (!webgl2(container.ownerDocument)) {
    report(STATES.unsupported);
    return () => undefined;
  }
  let stopped = false;
  let stop = (): void => undefined;
  void load().then(
    (create) => {
      if (!stopped) stop = draw(container, report, create);
    },
    () => {
      if (!stopped) report(STATES.failed);
    },
  );
  return () => {
    stopped = true;
    stop();
  };
}

// Draws the map in `container` with `create`, and restyles it whenever the root changes its
// palette. Its colour is the one that the container shows (`bg-map` in index.css). The app credits
// the sources of the map itself: MapLibre shows no attribution of its own. MapLibre asks WebGL 2
// for a context of its own, with options of its own, which a browser can refuse after the probe:
// it throws, and the browser cannot draw the map. So when it throws once it has made the map,
// which it then removes.
function draw(
  container: HTMLElement,
  report: (state: MapState) => void,
  create: Create,
): () => void {
  const root = container.ownerDocument.documentElement;
  const style = () => mapStyle(shown(root), getComputedStyle(container).backgroundColor);
  let made: Drawn | undefined;
  try {
    const map = create({
      container,
      style: style(),
      attributionControl: false,
      locale: { 'Map.Title': text('map.title') },
    });
    made = map;
    map.on('load', () => {
      report(STATES.ready);
    });
    const palette = new MutationObserver(() => {
      map.setStyle(style());
    });
    palette.observe(root, { attributeFilter: ['data-theme', 'data-scheme'] });
    return () => {
      palette.disconnect();
      map.remove();
    };
  } catch {
    made?.remove();
    report(STATES.unsupported);
    return () => undefined;
  }
}
