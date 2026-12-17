import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import type { MapOptions, StyleSpecification } from 'maplibre-gl';
import { afterEach, describe, expect, test, vi } from 'vitest';

import {
  type Create,
  MESSAGES,
  type MapState,
  STATES,
  mapStyle,
  showMap,
  shown,
  webgl2,
} from './map';
import { THEMES, SCHEMES } from './theme';

const CONTRACT = JSON.parse(
  readFileSync(resolve(import.meta.dirname, '../../../strings/fr.json'), 'utf8'),
) as Record<string, string>;

const root = document.documentElement;
const palette = (theme: string, scheme: string) => {
  root.setAttribute('data-theme', theme);
  root.setAttribute('data-scheme', scheme);
};
const tick = () => new Promise((done) => setTimeout(done));

afterEach(() => {
  root.removeAttribute('data-theme');
  root.removeAttribute('data-scheme');
  document.head.replaceChildren();
  document.body.replaceChildren();
  vi.restoreAllMocks();
});

test('shown reads the palette that theme.ts set on the root, Givre light when it knows none', () => {
  expect(shown(root)).toEqual({ theme: 'givre', scheme: 'light' });
  palette('poudreuse', 'dark');
  expect(shown(root)).toEqual({ theme: 'poudreuse', scheme: 'dark' });
  palette('Poudreuse', 'Dark');
  expect(shown(root)).toEqual({ theme: 'givre', scheme: 'light' });
});

describe('mapStyle', () => {
  test('gives each palette its own variant, with the background that it is given', () => {
    const names = THEMES.flatMap((theme) =>
      SCHEMES.map((scheme) => {
        const style = mapStyle({ theme, scheme }, `the map of ${theme} ${scheme}`);
        expect(style.version).toBe(8);
        expect(style.sources).toEqual({});
        expect(style.layers).toEqual([
          {
            id: 'background',
            type: 'background',
            paint: { 'background-color': `the map of ${theme} ${scheme}` },
          },
        ]);
        return style.name;
      }),
    );
    expect(names).toEqual([
      'schuss-givre-light',
      'schuss-givre-dark',
      'schuss-poudreuse-light',
      'schuss-poudreuse-dark',
    ]);
  });
});

// A canvas whose WebGL 2 context the test gives, or refuses with null. It always gives WebGL 1.
function canvases(context: { getExtension(name: string): unknown } | null) {
  const webgl1 = { getExtension: () => null };
  return vi
    .spyOn(HTMLCanvasElement.prototype, 'getContext')
    .mockImplementation(((id: string) =>
      id === 'webgl2' ? context : id === 'webgl' ? webgl1 : null) as never);
}

describe('webgl2', () => {
  test('is true when the browser gives a WebGL 2 context, which the probe releases', () => {
    const loseContext = vi.fn();
    const getExtension = vi.fn((name: string) =>
      name === 'WEBGL_lose_context' ? { loseContext } : null,
    );
    canvases({ getExtension });
    expect(webgl2(document)).toBe(true);
    expect(loseContext).toHaveBeenCalledOnce();
  });

  test('is true when the context cannot be released', () => {
    canvases({ getExtension: () => null });
    expect(webgl2(document)).toBe(true);
  });

  test('is false without WebGL 2, even with WebGL 1', () => {
    canvases(null);
    expect(webgl2(document)).toBe(false);
  });
});

// MapLibre as the test sees it: the options it got, the styles set since, its listeners.
class FakeMap {
  styles: StyleSpecification[] = [];
  removed = false;
  private readonly listeners = new EventTarget();
  constructor(readonly options: MapOptions) {}
  on(type: string, listener: () => void) {
    this.listeners.addEventListener(type, listener);
  }
  fire(type: string) {
    this.listeners.dispatchEvent(new Event(type));
  }
  setStyle(style: StyleSpecification) {
    this.styles.push(style);
  }
  remove() {
    this.removed = true;
  }
}

// A container whose colour, the one of the map in index.css, differs in each scheme: keywords stand
// in for the colours of the theme. The map is drawn by `create`, which MapLibre loads, once the
// test lets `load` resolve (at once by default).
function show({
  create,
  load,
}: {
  create?: Create;
  load?: (create: Create) => Promise<Create>;
} = {}) {
  const sheet = document.createElement('style');
  sheet.textContent = `.map{background-color:transparent}
    [data-scheme="dark"] .map{background-color:currentcolor}`;
  document.head.append(sheet);
  const container = document.createElement('div');
  container.className = 'map';
  document.body.append(container);
  const maps: FakeMap[] = [];
  const states: MapState[] = [];
  const made: Create =
    create ??
    ((options) => {
      const map = new FakeMap(options);
      maps.push(map);
      return map;
    });
  const loads = vi.fn(() => (load ?? ((given: Create) => Promise.resolve(given)))(made));
  const stop = showMap(container, (state) => states.push(state), loads);
  return { container, maps, states, stop, loads };
}

const background = (style: MapOptions['style']) =>
  typeof style === 'object' && style.layers[0]?.type === 'background'
    ? style.layers[0].paint?.['background-color']
    : null;

// The colour that the container shows: show() makes it differ from one scheme to the other.
const shownColour = (container: HTMLElement) => getComputedStyle(container).backgroundColor;

describe('showMap', () => {
  test('draws the map in its container, in the palette and the colour that the page shows', async () => {
    canvases({ getExtension: () => null });
    palette('poudreuse', 'dark');
    const { container, maps, states, loads } = show();
    await tick();
    expect(loads).toHaveBeenCalledOnce();
    expect(maps).toHaveLength(1);
    const options = maps[0]?.options;
    expect(options?.container).toBe(container);
    expect(typeof options?.style === 'object' && options.style.name).toBe('schuss-poudreuse-dark');
    expect(background(options?.style)).toBe(shownColour(container));
    expect(states).toEqual([]);
    // Named by the contract, its sources credited by the shell rather than by MapLibre.
    expect(options?.locale).toEqual({ 'Map.Title': CONTRACT['map.title'] });
    expect(options?.attributionControl).toBe(false);
  });

  test('says that the map is ready once MapLibre has loaded it', async () => {
    canvases({ getExtension: () => null });
    const { maps, states } = show();
    await tick();
    maps[0]?.fire('load');
    expect(states).toEqual(['ready']);
  });

  test('restyles the map when the theme or the scheme of the page changes', async () => {
    canvases({ getExtension: () => null });
    palette('givre', 'light');
    const { container, maps } = show();
    await tick();
    const light = shownColour(container);
    root.setAttribute('data-scheme', 'dark');
    await tick();
    const dark = shownColour(container);
    root.setAttribute('data-theme', 'poudreuse');
    await tick();
    expect(dark).not.toBe(light);
    expect(background(maps[0]?.options.style)).toBe(light);
    expect(maps[0]?.styles.map((style) => [style.name, background(style)])).toEqual([
      ['schuss-givre-dark', dark],
      ['schuss-poudreuse-dark', dark],
    ]);
  });

  test('once stopped, removes the map and no longer follows the page', async () => {
    canvases({ getExtension: () => null });
    const { maps, stop } = show();
    await tick();
    stop();
    palette('poudreuse', 'dark');
    await tick();
    expect(maps[0]?.removed).toBe(true);
    expect(maps[0]?.styles).toEqual([]);
  });

  test('stopped before MapLibre has loaded, never draws the map', async () => {
    canvases({ getExtension: () => null });
    let loaded: () => void = () => undefined;
    const { maps, states, stop } = show({
      load: (create) =>
        new Promise((resolve) => {
          loaded = () => {
            resolve(create);
          };
        }),
    });
    stop();
    loaded();
    await tick();
    expect(maps).toEqual([]);
    expect(states).toEqual([]);
  });

  test('without WebGL 2, says so, draws nothing and does not load MapLibre', async () => {
    canvases(null);
    const { maps, states, stop, loads } = show();
    await tick();
    expect(states).toEqual(['unsupported']);
    expect(maps).toEqual([]);
    expect(loads).not.toHaveBeenCalled();
    expect(stop).not.toThrow();
  });

  test('says so too when MapLibre refuses WebGL 2 after the probe', async () => {
    canvases({ getExtension: () => null });
    const { states, stop } = show({
      create: () => {
        throw new Error('WebGL2 is required to display this map.');
      },
    });
    await tick();
    expect(states).toEqual(['unsupported']);
    expect(stop).not.toThrow();
  });

  test('says nothing when MapLibre fails to load after it was stopped', async () => {
    canvases({ getExtension: () => null });
    let fail: () => void = () => undefined;
    const { maps, states, stop } = show({
      load: () =>
        new Promise((_, reject) => {
          fail = () => {
            reject(new Error('offline'));
          };
        }),
    });
    stop();
    fail();
    await tick();
    expect(states).toEqual([]);
    expect(maps).toEqual([]);
  });

  test('removes the map and says that it cannot show it when MapLibre fails after making it', async () => {
    canvases({ getExtension: () => null });
    const unhandled = vi.fn();
    process.on('unhandledRejection', unhandled);
    const made: FakeMap[] = [];
    const { states } = show({
      create: (options) => {
        const map = new FakeMap(options);
        map.on = () => {
          throw new Error('MapLibre cannot listen to its map');
        };
        made.push(map);
        return map;
      },
    });
    await tick();
    await tick();
    process.off('unhandledRejection', unhandled);
    expect(states).toEqual(['unsupported']);
    expect(made.map(({ removed }) => removed)).toEqual([true]);
    expect(unhandled).not.toHaveBeenCalled();
  });

  test('says that the map failed when MapLibre does not load, which is no refusal', async () => {
    canvases({ getExtension: () => null });
    const { maps, states } = show({ load: () => Promise.reject(new Error('offline')) });
    await tick();
    expect(states).toEqual(['failed']);
    expect(maps).toEqual([]);
  });
});

test('every state but loading and ready has a text of the contract, which the shell shows', () => {
  const texts = Object.values(STATES).map((state) => {
    const key = MESSAGES[state];
    return [state, key === undefined ? undefined : CONTRACT[key]];
  });
  expect(texts).toEqual([
    [STATES.loading, undefined],
    [STATES.ready, undefined],
    [STATES.unsupported, CONTRACT['map.unavailable']],
    [STATES.failed, CONTRACT['map.failed']],
  ]);
});
