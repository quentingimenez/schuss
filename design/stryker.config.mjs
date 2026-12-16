// Mutation testing of the JavaScript of the design lane: the colour maths, the gate, the build and
// the marks.
// node:test has no Stryker runner: the command runner runs the whole suite for each mutant, in one
// process (--test-isolation=none), so that the marks are drawn once for all the test files. It
// leaves out the test that compares the committed dist/ with the build: any change to what the
// build writes fails it, so it would hide the mutants that no test of meaning kills. The CI runs
// it in design-tests, and design-dist compares dist/ too.
export default {
  mutate: ['*.mjs', '!stryker.config.mjs'],
  testRunner: 'command',
  commandRunner: { command: 'node --test --test-isolation=none --test-skip-pattern="committed dist" tests/*.test.mjs' },
  coverageAnalysis: 'off',
  // Four workers, as on the runner of the CI. A run of the suite takes a few seconds; a mutant
  // that has not finished it 30 s past one and a half times the first run is a timeout.
  concurrency: 4,
  timeoutMS: 30000,
  reporters: ['clear-text', 'progress'],
  // Kill or justify: any surviving mutant fails the run. A justified one carries a
  // `// Stryker disable next-line <mutator>: <reason>` comment next to the code.
  thresholds: { high: 100, low: 100, break: 100 },
  tempDirName: '.stryker-tmp',
};
