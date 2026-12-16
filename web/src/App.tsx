import { text } from './lib/strings';

// The shell of the app. The map, its controls and the offline app come with wave 1.
export function App() {
  return (
    <main className="flex min-h-dvh flex-col items-center justify-center gap-2 bg-bg p-6 font-sans text-text">
      <title>{text('app.name')}</title>
      <h1 className="text-3xl font-bold">{text('app.name')}</h1>
      <p role="status" className="text-text2">
        {text('map.loading')}
      </p>
    </main>
  );
}
