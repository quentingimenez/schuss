// What mutate-diff.mjs stands on, in Stryker itself: a range `file:start-end` of `--mutate` tests
// the mutants that these lines hold whole, bounds included, and no other. The stand-in of the
// other tests cannot tell. These run the Stryker of the lane, through the script, on a module of
// six lines in a directory of its own. Stryker does not run them for each mutant: a run of the
// suite would start two runs of Stryker (stryker.config.mjs).
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { REPORT, main } from '../mutate-diff.mjs';
import config from '../stryker.config.mjs';

const BIN = fileURLToPath(new URL('../node_modules/.bin', import.meta.url));

// Each line holds an arrow function and an operator, but for `c`, whose function is on two lines.
const MODULE = [
  'export const a = (x) => x + 1;',
  'export const b = (x) => x - 1;',
  'export const c = (x) =>',
  '  x * 2;',
  'export const d = (x) => x / 2;',
  'export const e = (x) => x % 2;',
];

// A Stryker whose tests always pass: each mutant it tests survives, and nothing breaks its run.
const CONFIG = {
  testRunner: 'command',
  commandRunner: { command: 'node --version' },
  coverageAnalysis: 'off',
  concurrency: 1,
  reporters: ['json'],
  jsonReporter: { fileName: REPORT },
  logLevel: 'off',
};

// Runs main where git says that the lines `ranges` of MODULE changed. Gives its exit code, what
// it said, and the lines that hold each mutant in the report of Stryker, as `first-last`.
function mutate(ranges) {
  const cwd = mkdtempSync(join(tmpdir(), 'schuss-design-stryker-'));
  writeFileSync(join(cwd, 'module.mjs'), `${MODULE.join('\n')}\n`);
  writeFileSync(join(cwd, 'stryker.config.json'), JSON.stringify(CONFIG));
  const hunks = ranges.flatMap(([start, end]) => [
    `@@ -${start},${end - start + 1} +${start},${end - start + 1} @@`,
    ...MODULE.slice(start - 1, end).map((line) => `+${line}`),
  ]);
  const diff = ['diff --git module.mjs module.mjs', '--- module.mjs', '+++ module.mjs', ...hunks, ''].join('\n');
  const run = ([command]) => ({ 'merge-base': '0123abc\n', diff, 'ls-files': '' })[command];
  const said = [];
  const env = { ...process.env, PATH: `${BIN}:${process.env.PATH}` };
  const code = main({ cwd, env, run, log: (line) => said.push(line) });
  const { files } = JSON.parse(readFileSync(join(cwd, REPORT), 'utf8'));
  const mutants = Object.values(files).flatMap((file) => file.mutants);
  return { code, said, lines: mutants.map(({ location }) => `${location.start.line}-${location.end.line}`) };
}

test('the real Stryker tests the mutants of the lines of a range, bounds included, and no other', () => {
  // Lines 2, and 4 to 5: not their neighbours 1, 3 and 6, nor the function of `c`, which starts
  // on line 3.
  const { code, said, lines } = mutate([[2, 2], [4, 5]]);
  assert.equal(code, 0);
  assert.deepEqual([...new Set(lines)].sort(), ['2-2', '4-4', '5-5']);
  assert.deepEqual(said, [`mutate-diff: ${lines.length} mutants tested`]);
});

test('the real Stryker tests no mutant that a range holds in part, and still writes its report', () => {
  // Line 3 holds the start of one mutant, and no mutant whole.
  const { code, said, lines } = mutate([[3, 3]]);
  assert.equal(code, 0);
  assert.deepEqual(lines, []);
  assert.deepEqual(said, ['mutate-diff: 0 mutants tested']);
});

test('the suite that Stryker runs for each mutant leaves out the tests that start Stryker', () => {
  assert.match(config.commandRunner.command, / --test-skip-pattern="real Stryker" /);
});
