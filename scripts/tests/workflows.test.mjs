// The names the ci-gate relies on: its own check, left out by name, and the sentinel.

import assert from 'node:assert/strict';
import { globSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { readConfig } from '../ci/gate.mjs';

const WORKFLOWS = fileURLToPath(new URL('../../.github/workflows/', import.meta.url));
const ROOT = fileURLToPath(new URL('../../', import.meta.url));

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

// The values of the lines `key: value` of a workflow, without their quotes.
function scalars(file, key) {
  const text = readFileSync(WORKFLOWS + file, 'utf8');
  return [...text.matchAll(new RegExp(`^[ \\t]+${key}:[ \\t]*(.*?)[ \\t]*$`, 'gm'))].map((match) =>
    match[1].replace(/^(["'])(.*)\1$/, '$2'),
  );
}

function only(list, what) {
  assert.equal(list.length, 1, `${what}: ${JSON.stringify(list)}`);
  return list[0];
}

// Evaluates the `${{ }}` of a workflow value as GitHub does, for the only forms these lines use:
// a dotted path into the context, and `a || b` (the first truthy operand, else the last one).
// Anything else throws, so that a new expression cannot slip past the tests below.
function evaluate(template, context) {
  const text = template.replace(/\$\{\{(.*?)\}\}/g, (_, expression) => {
    let value;
    for (const operand of expression.split('||').map((part) => part.trim())) {
      if (!/^[a-z_][\w-]*(\.[a-z_][\w-]*)*$/i.test(operand)) {
        throw new Error(`unknown expression ${JSON.stringify(expression)} in ${template}`);
      }
      value = operand.split('.').reduce((object, key) => {
        if (object === null || typeof object !== 'object' || !Object.hasOwn(object, key)) {
          throw new Error(`no ${operand} in the context of ${template}`);
        }
        return object[key];
      }, context);
      if (value) break;
    }
    return String(value ?? '');
  });
  if (text.includes('${{')) throw new Error(`unknown expression in ${template}`);
  return text;
}

// The contexts of a run for a PR whose base is `base`, and for a push to `branch`.
const onPr = (base) => ({
  github: {
    event_name: 'pull_request',
    base_ref: base,
    ref_name: '14/merge',
    event: { pull_request: { number: 14, base: { ref: base } } },
  },
});
const onPush = (branch) => ({
  github: { event_name: 'push', base_ref: '', ref_name: branch, event: {} },
});

// The name of the sentinel check that a run of repo.yml creates, in a context.
function sentinelOfRun(context) {
  const names = scalars('repo.yml', 'name').filter((value) => value.startsWith('repo checks'));
  return evaluate(only(names, 'sentinel jobs'), context);
}

// What the gate step of ci-gate.yml gives the gate, in a context.
function gateEnv(context) {
  const env = {};
  for (const key of ['PR_NUMBER', 'PR_BASE_REF', 'GATE_SENTINEL']) {
    env[key] = evaluate(only(scalars('ci-gate.yml', key), key), context);
  }
  return env;
}

test('only the gate workflow runs a check named ci-gate', () => {
  assert.deepEqual(filesNaming('ci-gate'), ['ci-gate.yml']);
});

test('only the repository workflow runs a check named repo checks…', () => {
  assert.deepEqual(filesNaming('repo checks.*'), ['repo.yml']);
});

// The sentinel names the base its run was for, and the gate waits for the one of the current base
// of the PR: after a change of base, the checks of the old one do not count.
test('the gate waits for the sentinel of a run on the base of the PR', () => {
  for (const base of ['main', 'fix/x']) {
    assert.equal(gateEnv(onPr(base)).GATE_SENTINEL, sentinelOfRun(onPr(base)), base);
  }
});

test('the gate does not take the sentinel of a run on another base', () => {
  assert.notEqual(gateEnv(onPr('main')).GATE_SENTINEL, sentinelOfRun(onPr('fix/x')));
  assert.notEqual(gateEnv(onPr('fix/x')).GATE_SENTINEL, sentinelOfRun(onPr('main')));
});

test('a push to main runs the sentinel of main', () => {
  assert.equal(sentinelOfRun(onPush('main')), 'repo checks (main)');
});

test('the gate accepts what its workflow gives it', () => {
  const env = { REPO: 'o/r', PR_HEAD_SHA: 'sha', GITHUB_TOKEN: 't', ...gateEnv(onPr('fix/x')) };
  const config = readConfig(env);
  assert.equal(config.prNumber, 14);
  assert.equal(config.baseRef, 'fix/x');
  assert.equal(config.family, 'repo checks');
});

test('the evaluator refuses the expressions it does not know', () => {
  const unknown = [
    "${{ github.base_ref && 'x' }}",
    "${{ format('{0}', github.ref_name) }}",
    "${{ 'main' }}",
    '${{ !github.base_ref }}',
    '${{ github.head_ref }}',
    '${{ github.base_ref.x }}',
    '${{ github.base_ref ',
  ];
  for (const template of unknown) assert.throws(() => evaluate(template, onPr('main')), template);
  const known = 'a ${{ github.base_ref || github.ref_name }} b';
  assert.equal(evaluate(known, onPush('main')), 'a main b');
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
    'node --test scripts/ci/tests/gate.test.mjs',
    'node scripts/ci/gate.mjs',
  ]);
  assert.deepEqual(values('ref'), ['${{ github.event.pull_request.base.sha }}']);
  for (const key of ['repository', 'path']) {
    assert.deepEqual(values(key), [], key);
  }
  // Flow-style steps would hide from the lines above.
  assert.doesNotMatch(text, /[{,]\s*["']?(uses|run)["']?\s*:/);
});

// The specifiers a module imports: static, dynamic with a literal, and for its side effects.
const SPECIFIER = /\bfrom\s*(['"])([^'"]+)\1|\bimport\s*\(\s*(['"])([^'"]+)\3\s*\)|^\s*import\s*(['"])([^'"]+)\5/gm;

// What the module at `file`, and the modules it imports by a relative path, import that the gate
// job does not have: a package, or a file outside scripts/ci, its sparse checkout.
function outsideTheGate(file, seen = new Set()) {
  if (seen.has(file)) return [];
  seen.add(file);
  const where = relative(ROOT, file).replaceAll('\\', '/');
  if (!where.startsWith('scripts/ci/')) return [`${where}: outside scripts/ci`];
  return [...readFileSync(file, 'utf8').matchAll(SPECIFIER)].flatMap((match) => {
    const specifier = match[2] ?? match[4] ?? match[6];
    if (specifier.startsWith('node:')) return [];
    if (specifier.startsWith('.')) return outsideTheGate(join(dirname(file), specifier), seen);
    return [`${where}: ${specifier}`];
  });
}

test('the tests the gate runs import no package and no file outside scripts/ci', () => {
  // The gate job checks out scripts/ci alone and installs nothing: a test that imports a package
  // passes in the repo checks and verify, and fails only there, for every PR.
  const text = readFileSync(`${WORKFLOWS}ci-gate.yml`, 'utf8');
  const [, patterns] = text.match(/^[ \t-]*run:[ \t]*node --test (.+)$/m);
  const files = patterns
    .trim()
    .split(/\s+/)
    .flatMap((pattern) => globSync(pattern, { cwd: ROOT }))
    .map((path) => join(ROOT, path));
  assert.notDeepEqual(files, []);
  assert.deepEqual(files.flatMap((file) => outsideTheGate(file)), []);
});
