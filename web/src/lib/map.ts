// The map of the app: MapLibre GL JS on the whole screen, in the palette that the page shows.
import type { MapOptions, StyleSpecification } from 'maplibre-gl';

import { text } from './strings';
import { type Appearance, SCHEMES, THEMES } from './theme';

// The states of the map, which the shell shows.
export const STATES = { loading: 'loading', ready: 'ready', unsupported: 'unsupported' } as const;
export type MapState = (typeof STATES)[keyof typeof STATES];

// What the shell asks of the map: open it in a container, hear its state; returns what removes it.
export type OpenMap = (container: HTMLElement, report: (state: MapState) => void) => () => void;

// What the app uses of a map of MapLibre, which `create` makes: a test gives its own.
export interface Drawn {
  on(type: 'load', listener: () => void): unknown;
  setStyle(style: StyleSpecification): unknown;
  remove(): void;
}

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

// Draws the map in `container`, made by `create`, and restyles it whenever the root changes its
// palette. Its colour is the one that the container shows (`bg-map` in index.css). The app credits
// the sources of the map itself: MapLibre shows no attribution of its own.
export function showMap(
  container: HTMLElement,
  report: (state: MapState) => void,
  create: (options: MapOptions) => Drawn,
): () => void {
  const page = container.ownerDocument;
  if (!webgl2(page)) {
    report(STATES.unsupported);
    return () => undefined;
  }
  const root = page.documentElement;
  const style = () => mapStyle(shown(root), getComputedStyle(container).backgroundColor);
  const map = create({
    container,
    style: style(),
    attributionControl: false,
    locale: { 'Map.Title': text('map.title') },
  });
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
}
