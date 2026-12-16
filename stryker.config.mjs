// Mutation testing of the repository scripts (scripts/ci). node:test has no Stryker runner:
// the command runner runs the whole suite for each mutant, which stays fast at this size.
// Agents pass `--mutate <changed ranges>` to mutate only their diff.
export default {
  mutate: ['scripts/ci/*.mjs'],
  testRunner: 'command',
  commandRunner: { command: 'npm run test:ci' },
  coverageAnalysis: 'off',
  reporters: ['clear-text', 'progress', 'json'],
  // Kill or justify: any surviving mutant fails the run. A justified one carries a
  // `// Stryker disable next-line <mutator>: <reason>` comment and a line in docs/verification.md.
  thresholds: { high: 100, low: 100, break: 100 },
  // The sandbox copies the repository, less what the other stages build or write (the
  // git-ignored outputs): Stryker cannot copy a link to a directory, such as the `debug` link that
  // SwiftPM leaves in ios/SchussKit/.build after the ios-kit stage of `cargo xtask verify`.
  ignorePatterns: [
    '/target',
    '/fuzz/target',
    '/fuzz/artifacts',
    '/fuzz/corpus',
    '/fuzz/coverage',
    '/core/fuzz/target',
    '/core/fuzz/artifacts',
    '/core/fuzz/corpus',
    '/core/fuzz/coverage',
    '/pipeline/fuzz/target',
    '/pipeline/fuzz/artifacts',
    '/pipeline/fuzz/corpus',
    '/pipeline/fuzz/coverage',
    '/mutants.out',
    '/mutants.out.old',
    '/reports',
    '/ios/build',
    '/ios/Schuss.xcodeproj',
    '/ios/SchussKit/.build',
    '/ios/SchussKit/.swiftpm',
    '/ios/SchussKit_mutated',
    '/web/dist',
    '/web/playwright-report',
    '/web/test-results',
    '/web/reports',
  ],
  tempDirName: '.stryker-tmp',
};
