// Mutation testing of the JavaScript of the design lane: the colour maths, the gate, the build,
// the marks and the script of the mutation itself. `npm run test:mutation` (mutate-diff.mjs)
// mutates the lines that a branch changes: it gives Stryker their ranges as `--mutate`, and reads
// the JSON report to count the mutants tested. `npm run test:mutation:full` mutates everything
// that `mutate` names.
// node:test has no Stryker runner: the command runner runs the whole suite for each mutant, in one
// process (--test-isolation=none), so that the marks are drawn once for all the test files. It
// leaves out the test that compares the committed dist/ with the build: any change to what the
// build writes fails it, so it would hide the mutants that no test of meaning kills. The CI runs
// it in design-tests, and design-dist compares dist/ too. It leaves out the tests that run the
// real Stryker as well (tests/stryker-contract.test.mjs): they test Stryker, not the lane, and
// each mutant would pay for two runs of it.
import { REPORT } from './mutate-diff.mjs';

export default {
  mutate: ['*.mjs', '!stryker.config.mjs'],
  testRunner: 'command',
  commandRunner: { command: 'node --test --test-isolation=none --test-skip-pattern="committed dist" --test-skip-pattern="real Stryker" tests/*.test.mjs' },
  coverageAnalysis: 'off',
  // Four workers, as on the runner of the CI. A run of the suite takes a few seconds; a mutant
  // that has not finished it 30 s past one and a half times the first run is a timeout.
  concurrency: 4,
  timeoutMS: 30000,
  reporters: ['clear-text', 'progress', 'json'],
  jsonReporter: { fileName: REPORT },
  // Kill or justify: any surviving mutant fails the run. A justified one carries a
  // `// Stryker disable next-line <mutator>: <reason>` comment next to the code.
  thresholds: { high: 100, low: 100, break: 100 },
  tempDirName: '.stryker-tmp',
};
