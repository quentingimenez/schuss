import { render, screen } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, test } from 'vitest';

import { App } from './App';

const CONTRACT = JSON.parse(
  readFileSync(resolve(import.meta.dirname, '../../strings/fr.json'), 'utf8'),
) as Record<string, string>;

test('the shell names the app and says that the map is loading, in the texts of the contract', () => {
  render(<App />);
  expect(screen.getByRole('main')).toBeInTheDocument();
  expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(CONTRACT['app.name']);
  expect(screen.getByRole('status').textContent).toBe(CONTRACT['map.loading']);
  expect(document.title).toBe(CONTRACT['app.name']);
});
