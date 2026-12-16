// Mutation testing of the JavaScript of style/: the style, its features, the review page and the
// build. node:test has no Stryker runner: the command runner runs the whole suite for each mutant.
export default {
  mutate: ['*.mjs', '!stryker.config.mjs'],
  testRunner: 'command',
  commandRunner: { command: 'npm test' },
  coverageAnalysis: 'off',
  reporters: ['clear-text', 'progress'],
  // Kill or justify: any surviving mutant fails the run. A justified one carries a
  // `// Stryker disable next-line <mutator>: <reason>` comment next to the code.
  thresholds: { high: 100, low: 100, break: 100 },
  // In place, not in a sandbox under style/: the build reads design/dist/ and the reference resort
  // outside style/, which a sandbox one level deeper would not find.
  inPlace: true,
  tempDirName: '.stryker-tmp',
};
