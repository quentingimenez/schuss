// Guards commitlint.config.mjs: the commit rules of CLAUDE.md (Conventional Commits, header and
// body lines of 100 characters at most, no Co-Authored-By trailer). Needs `npm ci` first.
import test from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';

import lint from '@commitlint/lint';
import load from '@commitlint/load';

const config = await load({}, { cwd: fileURLToPath(new URL('../..', import.meta.url)) });
const options = config.parserPreset ? { parserOpts: config.parserPreset.parserOpts } : {};

async function check(message) {
  const result = await lint(message, config.rules, { ...options, plugins: config.plugins });
  return { valid: result.valid, rules: result.errors.map((error) => error.name) };
}

test('accepts a conventional header with a body and no trailer', async () => {
  assert.deepEqual(await check('feat(core): add the run graph\n\nBuild the graph from the bundle.\n'), {
    valid: true,
    rules: [],
  });
});

test('rejects a header without a type', async () => {
  const result = await check('Add the run graph');
  assert.equal(result.valid, false);
  assert.ok(result.rules.includes('type-empty'), result.rules.join(', '));
});

test('accepts a 100-character header and rejects 101', async () => {
  const prefix = 'fix(core): ';
  const header100 = prefix + 'a'.repeat(100 - prefix.length);
  assert.equal(header100.length, 100);
  assert.deepEqual(await check(header100), { valid: true, rules: [] });
  const result = await check(`${header100}a`);
  assert.deepEqual(result.rules, ['header-max-length']);
});

test('accepts a 100-character body line and rejects 101', async () => {
  const line100 = 'b'.repeat(100);
  assert.deepEqual(await check(`docs: explain the gate\n\n${line100}\n`), { valid: true, rules: [] });
  const result = await check(`docs: explain the gate\n\n${line100}b\n`);
  assert.deepEqual(result.rules, ['body-max-line-length']);
});

test('rejects a Co-Authored-By trailer, whatever its case', async () => {
  for (const trailer of ['Co-Authored-By: Someone <a@b.c>', 'co-authored-by: Someone <a@b.c>']) {
    const result = await check(`chore: tidy\n\nBody.\n\n${trailer}\n`);
    assert.deepEqual(result.rules, ['no-co-authored-by'], trailer);
  }
});

test('accepts a body that only mentions co-authors in passing', async () => {
  assert.deepEqual(await check('docs: explain the rules\n\nThe rules forbid a Co-Authored-By trailer.\n'), {
    valid: true,
    rules: [],
  });
});
