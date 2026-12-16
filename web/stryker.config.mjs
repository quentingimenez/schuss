// Mutation testing of the lines of the app that a branch changes: `npm run test:mutation`
// (scripts/mutate-diff.mjs) gives Stryker the changed ranges as `mutate`.
export default {
  testRunner: 'vitest',
  plugins: ['@stryker-mutator/vitest-runner'],
  reporters: ['clear-text', 'progress'],
  // Kill or justify: any mutant left undetected fails the run. A justified one carries a
  // `// Stryker disable next-line <mutator>: <reason>` comment next to the code.
  thresholds: { high: 100, low: 100, break: 100 },
  // In place, not in a sandbox under web/: the app imports its contracts from outside web/
  // (strings/, design/dist/), which a sandbox one level deeper would not find.
  inPlace: true,
  tempDirName: '.stryker-tmp',
};
