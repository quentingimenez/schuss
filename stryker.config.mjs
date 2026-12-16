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
  // In place, not in a sandbox: a sandbox copies the whole repository, which holds what the other
  // stages build, and Stryker cannot copy a link to a directory (the `debug` link of SwiftPM in
  // ios/SchussKit/.build, after the ios-kit stage of `cargo xtask verify`).
  inPlace: true,
  tempDirName: '.stryker-tmp',
};
