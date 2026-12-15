// The names the ci-gate relies on: its own check, left out by name, and the sentinel.

import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const WORKFLOWS = fileURLToPath(new URL('../../.github/workflows/', import.meta.url));

// Files whose text gives a check run the name `name`: a job `name:` or a job id of that name.
function filesNaming(name) {
  const named = new RegExp(`^[ \\t]+name:\\s*["']?${name}["']?\\s*$`, 'm');
  const id = new RegExp(`^  ${name}:\\s*$`, 'm');
  return readdirSync(WORKFLOWS)
    .filter((file) => /\.ya?ml$/.test(file))
    .filter((file) => {
      const text = readFileSync(WORKFLOWS + file, 'utf8');
      return named.test(text) || id.test(text);
    })
    .sort();
}

test('only the gate workflow runs a check named ci-gate', () => {
  assert.deepEqual(filesNaming('ci-gate'), ['ci-gate.yml']);
});

test('only the repository workflow runs the sentinel check', () => {
  assert.deepEqual(filesNaming('repo checks'), ['repo.yml']);
});

test('the gate checks out its scripts from the base branch only', () => {
  const text = readFileSync(`${WORKFLOWS}ci-gate.yml`, 'utf8');
  const refs = [...text.matchAll(/^[ \t]+ref:[ \t]*(.+)$/gm)].map((match) => match[1].trim());

  assert.deepEqual(refs, ['${{ github.event.pull_request.base.sha }}']);
});
