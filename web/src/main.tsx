import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import { App } from './App';
import './index.css';
import { type OpenMap, showMap } from './lib/map';
import { maplibre } from './lib/maplibre';
import { rootOf } from './lib/page';
import { register } from './lib/pwa';
import { DEVICE_DARK, STORAGE_KEY, follow } from './lib/theme';

follow(document.documentElement, () => localStorage.getItem(STORAGE_KEY), matchMedia(DEVICE_DARK));
void register(navigator.serviceWorker);

const openMap: OpenMap = (container, report) => showMap(container, report, maplibre);

createRoot(rootOf(document)).render(
  <StrictMode>
    <App openMap={openMap} />
  </StrictMode>,
);
