import js from '@eslint/js';
import { defineConfig } from 'eslint/config';
import reactHooks from 'eslint-plugin-react-hooks';
import globals from 'globals';
import tseslint from 'typescript-eslint';

export default defineConfig(
  // What the build, the end-to-end tests and Stryker write.
  { ignores: ['dist', 'playwright-report', 'test-results', 'reports', '.stryker-tmp'] },
  {
    extends: [js.configs.recommended, tseslint.configs.strictTypeChecked],
    languageOptions: {
      // The app runs in the browser: src/tsconfig.json has no types of Node either.
      globals: globals.browser,
      parserOptions: {
        project: ['./src/tsconfig.json', './tsconfig.json'],
        tsconfigRootDir: import.meta.dirname,
      },
    },
  },
  // Node runs the rest: the tests, the configs and the scripts of the lane.
  {
    files: [
      '*.{js,mjs,ts}',
      'scripts/**',
      'tests/**',
      'e2e/**',
      'src/**/*.test.{ts,tsx}',
      'src/test/**',
    ],
    languageOptions: { globals: { ...globals.browser, ...globals.node } },
  },
  // The JavaScript of the lane (its configs and scripts) is not in the TypeScript project.
  { files: ['**/*.{js,mjs}'], extends: [tseslint.configs.disableTypeChecked] },
  {
    files: ['src/**/*.tsx'],
    plugins: { 'react-hooks': reactHooks },
    rules: reactHooks.configs.recommended.rules,
  },
);
