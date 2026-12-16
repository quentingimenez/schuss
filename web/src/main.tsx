import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import { App } from './App';
import './index.css';
import { STORAGE_KEY, follow } from './lib/theme';

follow(
  document.documentElement,
  () => localStorage.getItem(STORAGE_KEY),
  matchMedia('(prefers-color-scheme: dark)'),
);

const root = document.getElementById('root');
if (root === null) throw new Error('index.html has no #root');
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
