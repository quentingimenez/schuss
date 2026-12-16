import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import { App } from './App';
import './index.css';
import { rootOf } from './lib/page';
import { DEVICE_DARK, STORAGE_KEY, follow } from './lib/theme';

follow(document.documentElement, () => localStorage.getItem(STORAGE_KEY), matchMedia(DEVICE_DARK));

createRoot(rootOf(document)).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
