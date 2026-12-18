import { act, render, screen } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { type Mock, expect, test, vi } from 'vitest';

import { App } from './App';
import type { MapState, OpenMap } from './lib/map';

const CONTRACT = JSON.parse(
  readFileSync(resolve(import.meta.dirname, '../../strings/fr.json'), 'utf8'),
) as Record<string, string>;

// A map that the test drives: where it was opened, what it reports, whether it was removed.
function fakeMap() {
  const map: { container?: HTMLElement; report?: (state: MapState) => void; stop: Mock } = {
    stop: vi.fn(),
  };
  const open: OpenMap = (container, report) => {
    map.container = container;
    map.report = report;
    return map.stop;
  };
  return { map, open };
}

test('the shell names the app and says that the map is loading, in the texts of the contract', () => {
  render(<App openMap={fakeMap().open} />);
  expect(screen.getByRole('main')).toBeInTheDocument();
  expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(CONTRACT['app.name']);
  expect(screen.getByRole('status').textContent).toBe(CONTRACT['map.loading']);
  expect(document.title).toBe(CONTRACT['app.name']);
});

test('the map opens in the shell, which credits its sources, and the status goes once it is ready', () => {
  const { map, open } = fakeMap();
  render(<App openMap={open} />);
  expect(screen.getByRole('main')).toContainElement(map.container ?? null);
  expect(map.container).toBeVisible();
  const sources = screen.getByRole('link', { name: CONTRACT['map.attribution'] ?? '' });
  expect(sources).toHaveAttribute('href', 'https://www.openstreetmap.org/copyright');
  act(() => {
    map.report?.('ready');
  });
  expect(screen.queryByRole('status')).toBeNull();
  expect(screen.queryByRole('alert')).toBeNull();
  expect(map.container).toBeVisible();
});

test('without WebGL 2, a message of the contract replaces the map', () => {
  const { map, open } = fakeMap();
  render(<App openMap={open} />);
  act(() => {
    map.report?.('unsupported');
  });
  expect(screen.getByRole('alert').textContent).toBe(CONTRACT['map.unavailable']);
  expect(map.container).not.toBeVisible();
  expect(screen.queryByRole('status')).toBeNull();
  expect(screen.queryByRole('link')).toBeNull();
});

test('when MapLibre does not load, a message of the contract says so in place of the map', () => {
  const { map, open } = fakeMap();
  render(<App openMap={open} />);
  act(() => {
    map.report?.('failed');
  });
  expect(screen.getByRole('alert').textContent).toBe(CONTRACT['map.failed']);
  expect(map.container).not.toBeVisible();
  expect(screen.queryByRole('status')).toBeNull();
  expect(screen.queryByRole('link')).toBeNull();
});

test('leaving the shell removes the map, and another way to open it opens it again', () => {
  const [first, second] = [fakeMap(), fakeMap()];
  const { rerender, unmount } = render(<App openMap={first.open} />);
  rerender(<App openMap={first.open} />);
  expect(first.map.stop).not.toHaveBeenCalled();
  rerender(<App openMap={second.open} />);
  expect(first.map.stop).toHaveBeenCalledOnce();
  expect(second.map.container).toBe(first.map.container);
  unmount();
  expect(second.map.stop).toHaveBeenCalledOnce();
});
