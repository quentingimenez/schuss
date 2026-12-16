import { Map as MapLibre, setWorkerUrl } from 'maplibre-gl';
import worker from 'maplibre-gl/dist/maplibre-gl-worker.mjs?url';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import { App } from './App';
import './index.css';
import { type OpenMap, showMap } from './lib/map';
import { rootOf } from './lib/page';
import { register } from './lib/pwa';
import { DEVICE_DARK, STORAGE_KEY, follow } from './lib/theme';

follow(document.documentElement, () => localStorage.getItem(STORAGE_KEY), matchMedia(DEVICE_DARK));
void register(navigator.serviceWorker);

// MapLibre runs its worker from a file of the build, which the service worker keeps.
setWorkerUrl(worker);
const openMap: OpenMap = (container, report) =>
  showMap(container, report, (options) => new MapLibre(options));

createRoot(rootOf(document)).render(
  <StrictMode>
    <App openMap={openMap} />
  </StrictMode>,
);
