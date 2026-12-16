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

// The sentinel names the branch its run was for, and the gate waits for the one of the current
// base of the PR: after a change of base, the checks of the old one do not count.
const BASE_OF_RUN = '${{ github.base_ref || github.ref_name }}';
const BASE_OF_PR = '${{ github.event.pull_request.base.ref }}';
const escape = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

test('only the gate workflow runs a check named ci-gate', () => {
  assert.deepEqual(filesNaming('ci-gate'), ['ci-gate.yml']);
});

test('only the repository workflow runs the sentinel check', () => {
  assert.deepEqual(filesNaming(`repo checks \\(${escape(BASE_OF_RUN)}\\)`), ['repo.yml']);
});

test('the gate waits for the sentinel of the current base of the PR', () => {
  const gate = readFileSync(`${WORKFLOWS}ci-gate.yml`, 'utf8');
  const sentinels = [...gate.matchAll(/^[ \t]+GATE_SENTINEL:[ \t]*(.*)$/gm)].map((match) => match[1]);
  assert.deepEqual(sentinels, [`"repo checks (${BASE_OF_PR})"`]);
  const repo = readFileSync(`${WORKFLOWS}repo.yml`, 'utf8');
  assert.match(repo, new RegExp(`^    name: repo checks \\(${escape(BASE_OF_RUN)}\\)$`, 'm'));
});

test('the gate checks out its scripts from the base branch only', () => {
  const text = readFileSync(`${WORKFLOWS}ci-gate.yml`, 'utf8');
  const values = (key) =>
    [...text.matchAll(new RegExp(`^[ \\t-]*["']?${key}["']?[ \\t]*:(.*)$`, 'gm'))].map((match) =>
      match[1].replace(/[ \t]+#.*$/, '').trim(),
    );

  // One checkout, of this repository, at the base commit, and two known commands: no second
  // checkout, no other action, no download. It catches a mistake; a PR can still edit this test.
  assert.deepEqual(values('uses'), [
    'actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1',
    'actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce',
  ]);
  assert.deepEqual(values('run'), [
    'node --test scripts/ci/tests/*.test.mjs',
    'node scripts/ci/gate.mjs',
  ]);
  assert.deepEqual(values('ref'), ['${{ github.event.pull_request.base.sha }}']);
  for (const key of ['repository', 'path']) {
    assert.deepEqual(values(key), [], key);
  }
  // Flow-style steps would hide from the lines above.
  assert.doesNotMatch(text, /[{,]\s*["']?(uses|run)["']?\s*:/);
});
