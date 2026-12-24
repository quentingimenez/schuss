// Mutation testing of the lines of design/ that the branch changes: `npm run test:mutation`.
// A skeleton, for the tests of tests/mutate-diff.test.mjs to run and fail on what they assert:
// nothing here is implemented yet (#58).

// Where Stryker writes its JSON report, from design/ (stryker.config.mjs).
export const REPORT = 'reports/mutation/mutation.json';

// Whether Stryker mutates `file`, a path from design/.
export function mutable(_file) {
  return false;
}

// The new lines of each hunk of `git diff -U0 --no-prefix`, in the files that Stryker mutates.
export function parseDiff(_text) {
  return [];
}

// The branch that the diff starts from.
export function upstream(_env) {
  return '';
}

// The mutants that Stryker tested, from its JSON report.
export function count(_report) {
  return -1;
}

// Mutates the changed lines, says what it tested, and gives the exit code.
export function main(_options = {}) {
  return -1;
}
