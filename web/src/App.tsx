import { useCallback, useState } from 'react';

import { MESSAGES, type MapState, type OpenMap, STATES } from './lib/map';
import { text } from './lib/strings';

// The shell of the app: the map on the whole screen and its sources; while it loads, a status; when
// the browser cannot draw it, or MapLibre did not load, a message in its place.
export function App({ openMap }: { openMap: OpenMap }) {
  const [state, setState] = useState<MapState>(STATES.loading);
  const message = MESSAGES[state];
  // The map goes with its container: React 19 calls the cleanup that a ref returns.
  const map = useCallback((container: HTMLDivElement) => openMap(container, setState), [openMap]);
  return (
    <main className="relative grid h-dvh place-items-center overflow-hidden bg-bg font-sans text-text">
      <title>{text('app.name')}</title>
      <h1 className="sr-only">{text('app.name')}</h1>
      <div ref={map} className="absolute inset-0 bg-map" hidden={message !== undefined} />
      {state === STATES.loading && (
        <p role="status" className="relative rounded-full bg-card px-4 py-2">
          {text('map.loading')}
        </p>
      )}
      {message !== undefined ? (
        <p role="alert" className="mx-6 max-w-md text-center text-lg">
          {text(message)}
        </p>
      ) : (
        <a
          href="https://www.openstreetmap.org/copyright"
          className="absolute right-0 bottom-0 bg-card px-2 py-1 text-xs text-text"
        >
          {text('map.attribution')}
        </a>
      )}
    </main>
  );
}
