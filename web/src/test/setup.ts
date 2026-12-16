import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';

// Vitest runs without globals: Testing Library cannot clean up after each test by itself.
afterEach(cleanup);
