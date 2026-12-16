// MapLibre GL JS, which the app loads only once the browser can draw a map: a megabyte that the
// shell, its status and its messages do not wait for. Its worker runs from its own file of the
// build, which the service worker keeps with the rest.
import worker from 'maplibre-gl/dist/maplibre-gl-worker.mjs?url';

import type { Create } from './map';

export async function maplibre(): Promise<Create> {
  const { Map: MapLibre, setWorkerUrl } = await import('maplibre-gl');
  setWorkerUrl(worker);
  return (options) => new MapLibre(options);
}
