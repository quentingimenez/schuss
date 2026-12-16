// Mutation testing of the lines of the lane that a branch changes: `npm run test:mutation`
// (scripts/mutate-diff.mjs) gives Stryker the changed ranges as `mutate`, and reads the JSON report
// to count the mutants tested.
import { REPORT } from './scripts/mutate-diff.mjs';

export default {
  testRunner: 'vitest',
  plugins: ['@stryker-mutator/vitest-runner'],
  reporters: ['clear-text', 'progress', 'json'],
  jsonReporter: { fileName: REPORT },
  // Kill or justify: any mutant left undetected fails the run. A justified one carries a disable
  // comment of Stryker next to the code, in the one form that web/CLAUDE.md gives.
  thresholds: { high: 100, low: 100, break: 100 },
  // In place, not in a sandbox under web/: the app imports its contracts from outside web/
  // (strings/, design/dist/), which a sandbox one level deeper would not find. The tests of the
  // scripts run them in child processes, which load the mutated code from there too.
  inPlace: true,
  tempDirName: '.stryker-tmp',
};
