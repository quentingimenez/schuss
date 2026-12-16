import { getWorkerUrl } from 'maplibre-gl';
import worker from 'maplibre-gl/dist/maplibre-gl-worker.mjs?url';
import { expect, test } from 'vitest';

import { maplibre } from './maplibre';

test('loads MapLibre GL JS, which runs its worker from its file of the build', async () => {
  const create = await maplibre();
  expect(getWorkerUrl()).toBe(worker);
  // What it makes is a map of MapLibre, which cannot draw under jsdom, that has no WebGL.
  expect(() => create({ container: document.createElement('div') })).toThrow();
});
