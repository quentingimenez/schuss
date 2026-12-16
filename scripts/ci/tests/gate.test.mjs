// Guards scripts/ci/gate.mjs: the aggregated gate passes only once every CI check run of
// the head commit is completed and green, without waiting for its own run.
// Ported from LiveChat's scripts/ci/tests/gate.test.mjs, with extra cases.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

import { GateError, defaultSleep, main, readConfig, runGate as runGateOn } from '../gate.mjs';

const SENTINEL = 'repo checks (main)';
const ENV = {
  REPO: 'o/r',
  PR_NUMBER: '14',
  PR_HEAD_SHA: 'sha',
  PR_BASE_REF: 'main',
  GATE_SENTINEL: SENTINEL,
  GITHUB_TOKEN: 'token',
  GATE_TIMEOUT_SECONDS: '30',
  GATE_POLL_SECONDS: '1',
  GATE_STABILITY_SECONDS: '2',
};
const REQUIRED = 'REPO PR_NUMBER PR_HEAD_SHA PR_BASE_REF GATE_SENTINEL GITHUB_TOKEN'.split(' ');
const MISSING_ALL = `missing environment variables: ${REQUIRED.join(', ')}`;
const CHECK_RUNS_PATH = '/repos/o/r/commits/sha/check-runs';
const PR_PATH = '/repos/o/r/pulls/14';
// The PR as GitHub gives it now: the same head and base as the event of the run.
const LIVE_PR = { number: 14, head: { sha: 'sha' }, base: { ref: 'main' } };

let nextId = 1;

function json(body, status = 200) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'content-type': 'application/json' },
  });
}

function run(name, status = 'completed', conclusion = 'success', app = 'github-actions') {
  const id = nextId;
  nextId += 1;
  return { id, name, status, conclusion, app: { slug: app } };
}

// Answers the read of the PR with its live state, and passes every other request on.
function withPr(inner) {
  return async (input, init) =>
    new URL(input).pathname === PR_PATH ? json(LIVE_PR) : inner(input, init);
}

// The fakes of most tests answer the check runs only: this runGate answers the read of the PR,
// which comes first, for them. The tests of that read call runGateOn with makeFetch.
function runGate(options) {
  return runGateOn({ ...options, fetchImpl: options.fetchImpl && withPr(options.fetchImpl) });
}

// Serves one page of check runs per call; the last page repeats.
function makeFetch(pages, calls = [], pr = LIVE_PR) {
  let pageIndex = 0;
  return async (input, init) => {
    const url = new URL(input);
    calls.push({ url, init });
    if (url.pathname === PR_PATH) return json(pr);
    if (url.pathname === CHECK_RUNS_PATH) {
      const current = pages[Math.min(pageIndex, pages.length - 1)];
      pageIndex += 1;
      return json(current);
    }
    throw new Error(`unexpected request: ${url.pathname}`);
  };
}

// Starts far from zero, so that a mutant computing `now() + start` cannot pass for `now() - start`.
const EPOCH = 1_000_000;

function clock() {
  let value = EPOCH;
  const sleeps = [];
  return {
    now: () => value,
    sleep: async (ms) => {
      sleeps.push(ms);
      value += ms;
    },
    sleeps,
  };
}

function gate(pages, env = ENV, extra = {}) {
  const { now, sleep } = clock();
  return runGate({ env, fetchImpl: makeFetch(pages), now, sleep, log: () => {}, ...extra });
}

function names(result) {
  return result.runs.map((item) => item.name).sort();
}

test('waits for the sentinel, then for stability, before concluding', async () => {
  const pending = run(SENTINEL, 'in_progress', null);
  const ok = run(SENTINEL);
  const fmt = run('fmt');
  const clippy = run('clippy');
  const result = await gate([
    { total_count: 1, check_runs: [pending] },
    { total_count: 3, check_runs: [ok, fmt, clippy] },
  ]);

  assert.deepEqual(names(result), ['clippy', 'fmt', SENTINEL]);
});

test('fails and names the failing check only', async () => {
  const pages = [{ total_count: 3, check_runs: [run(SENTINEL), run('clippy', 'completed', 'failure'), run('fmt')] }];

  await assert.rejects(gate(pages), (error) => {
    assert.ok(error instanceof GateError);
    assert.match(error.message, /1 failing check\(s\)/);
    assert.match(error.message, /- clippy \(failure\)/);
    assert.doesNotMatch(error.message, /fmt/);
    assert.deepEqual(error.details.runs.map((item) => item.name), [SENTINEL, 'clippy', 'fmt']);
    return true;
  });
});

for (const conclusion of ['failure', 'cancelled', 'timed_out', 'action_required', 'stale']) {
  test(`fails on a completed check concluded ${conclusion}`, async () => {
    const pages = [{ total_count: 2, check_runs: [run(SENTINEL), run('tests', 'completed', conclusion)] }];
    await assert.rejects(gate(pages), new RegExp(`tests \\(${conclusion}\\)`));
  });
}

test('fails on a completed check without conclusion, and says so', async () => {
  const pages = [{ total_count: 2, check_runs: [run(SENTINEL), run('tests', 'completed', null)] }];
  await assert.rejects(gate(pages), /tests \(unknown conclusion\)/);
});

test('accepts skipped and neutral checks', async () => {
  const pages = [
    {
      total_count: 3,
      check_runs: [run(SENTINEL), run('release draft', 'completed', 'skipped'), run('audit', 'completed', 'neutral')],
    },
  ];

  assert.deepEqual(names(await gate(pages)), ['audit', 'release draft', SENTINEL]);
});

test('ignores its own check, which stays in progress during the whole gate', async () => {
  const pages = [{ total_count: 3, check_runs: [run('ci-gate', 'in_progress', null), run(SENTINEL), run('fmt')] }];

  assert.deepEqual(names(await gate(pages)), ['fmt', SENTINEL]);
});

test('does not ignore a check named ci-gate from another app', async () => {
  const pages = [
    { total_count: 2, check_runs: [run(SENTINEL), run('ci-gate', 'completed', 'failure', 'some-other-app')] },
  ];

  await assert.rejects(gate(pages), /ci-gate \(failure\)/);
});

test('waits for a check run that appears after the first pass', async () => {
  const ok = run(SENTINEL);
  const fmt = run('fmt');
  const testPending = run('test (ubuntu-latest)', 'in_progress', null);
  const testOk = run('test (ubuntu-latest)');
  const result = await gate([
    { total_count: 2, check_runs: [ok, fmt] },
    { total_count: 3, check_runs: [ok, fmt, testPending] },
    { total_count: 3, check_runs: [ok, fmt, testOk] },
  ]);

  assert.deepEqual(names(result), ['fmt', SENTINEL, 'test (ubuntu-latest)']);
});

test('waits the whole stability window before concluding', async () => {
  const c = clock();
  const pages = [{ total_count: 2, check_runs: [run(SENTINEL), run('fmt')] }];
  const result = await runGate({ env: ENV, fetchImpl: makeFetch(pages), now: c.now, sleep: c.sleep, log: () => {} });

  // First complete pass at t=0 starts the window; it closes at t >= 2 s with 1 s polls.
  assert.equal(result.elapsedMs, 2000);
});

test('restarts the stability window when a new completed check appears', async () => {
  const c = clock();
  const ok = run(SENTINEL);
  const fmt = run('fmt');
  const late = run('late check');
  const pages = [
    { total_count: 2, check_runs: [ok, fmt] },
    { total_count: 2, check_runs: [ok, fmt] },
    { total_count: 3, check_runs: [ok, fmt, late] },
  ];
  const result = await runGate({ env: ENV, fetchImpl: makeFetch(pages), now: c.now, sleep: c.sleep, log: () => {} });

  // The window restarts at t=2 s when the third check appears, and closes at t=4 s.
  assert.equal(result.elapsedMs, 4000);
  assert.deepEqual(names(result), ['fmt', 'late check', SENTINEL]);
});

test('times out when the sentinel never appears', async () => {
  const pages = [{ total_count: 0, check_runs: [] }];

  await assert.rejects(gate(pages, { ...ENV, GATE_TIMEOUT_SECONDS: '3' }), (error) => {
    assert.ok(error instanceof GateError);
    assert.match(error.message, /ci-gate timeout after 3 s/);
    assert.match(error.message, /sentinel "repo checks \(main\)" missing/);
    return true;
  });
});

test('times out when a check run stays in progress, and names it', async () => {
  const pages = [{ total_count: 2, check_runs: [run(SENTINEL), run('test (ubuntu-latest)', 'in_progress', null)] }];

  await assert.rejects(gate(pages, { ...ENV, GATE_TIMEOUT_SECONDS: '3' }), (error) => {
    assert.ok(error instanceof GateError);
    assert.match(error.message, /timeout/);
    assert.match(error.message, /checks still running: test \(ubuntu-latest\) \(in_progress\)/);
    return true;
  });
});

test('reads every page of check runs', async () => {
  const first = Array.from({ length: 100 }, (_, i) => run(`job ${i}`));
  const second = [run(SENTINEL), run('job 100', 'completed', 'failure')];
  const calls = [];
  let call = 0;
  const fetchImpl = async (input, init) => {
    const url = new URL(input);
    calls.push({ url, init });
    call += 1;
    const page = Number(url.searchParams.get('page'));
    return json({ total_count: 102, check_runs: page === 1 ? first : second });
  };
  const { now, sleep } = clock();

  await assert.rejects(runGate({ env: ENV, fetchImpl, now, sleep, log: () => {} }), /job 100 \(failure\)/);
  assert.deepEqual(calls.map((c) => c.url.searchParams.get('page')), ['1', '2']);
  assert.equal(calls[0].url.searchParams.get('per_page'), '100');
  assert.equal(calls[0].url.searchParams.get('filter'), 'latest');
  assert.equal(call, 2);
});

test('sends the token and the GitHub API headers', async () => {
  const calls = [];
  const pages = [{ total_count: 1, check_runs: [run(SENTINEL)] }];
  const { now, sleep } = clock();

  await runGate({ env: ENV, fetchImpl: makeFetch(pages, calls), now, sleep, log: () => {} });

  const headers = calls[0].init.headers;
  assert.equal(calls[0].url.origin, 'https://api.github.com');
  assert.equal(headers.authorization, 'Bearer token');
  assert.equal(headers.accept, 'application/vnd.github+json');
  assert.equal(headers['x-github-api-version'], '2022-11-28');
  assert.equal(headers['user-agent'], 'schuss-ci-gate');
});

test('retries a 5xx or 429 answer, then succeeds', async () => {
  for (const status of [500, 502, 429]) {
    let call = 0;
    const c = clock();
    const sentinel = run(SENTINEL);
    const fetchImpl = async () => {
      call += 1;
      if (call === 1) return new Response('busy', { status, statusText: 'Busy' });
      return json({ total_count: 1, check_runs: [sentinel] });
    };

    const result = await runGate({ env: ENV, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} });

    assert.deepEqual(names(result), [SENTINEL]);
    assert.equal(c.sleeps[0], 1000, `backs off 1 s after a ${status}`);
  }
});

test('retries a network error, then gives up after three attempts', async () => {
  let call = 0;
  const c = clock();
  const fetchImpl = async () => {
    call += 1;
    throw new Error('ECONNRESET');
  };

  await assert.rejects(runGate({ env: ENV, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} }), /ECONNRESET/);
  assert.equal(call, 3);
  assert.deepEqual(c.sleeps, [1000, 2000]);
});

test('does not retry a 4xx answer other than 429', async () => {
  let call = 0;
  const fetchImpl = async () => {
    call += 1;
    return new Response('{"message":"Not Found"}', { status: 404, statusText: 'Not Found' });
  };
  const { now, sleep } = clock();

  await assert.rejects(runGate({ env: ENV, fetchImpl, now, sleep, log: () => {} }), (error) => {
    assert.ok(error instanceof GateError);
    assert.equal(error.name, 'GateError');
    assert.match(error.message, /GitHub API 404 Not Found for \/repos\/o\/r\/commits\/sha\/check-runs/);
    assert.match(error.message, /Not Found"\}/);
    return true;
  });
  assert.equal(call, 1);
});

test('readConfig lists every missing variable', () => {
  assert.throws(() => readConfig({}), { message: MISSING_ALL });
  for (const name of REQUIRED) {
    assert.throws(() => readConfig({ ...ENV, [name]: '' }), {
      name: 'GateError',
      message: `missing environment variables: ${name}`,
    });
  }
});

test('readConfig wants the sentinel of the base of the PR', () => {
  for (const sentinel of ['repo checks', 'repo checks (fix/x)', 'repo checks (main) (x)']) {
    assert.throws(() => readConfig({ ...ENV, GATE_SENTINEL: sentinel }), {
      name: 'GateError',
      message: `GATE_SENTINEL must end with " (main)", the base of the PR, got "${sentinel}"`,
    });
  }
  const config = readConfig({ ...ENV, PR_BASE_REF: 'fix/x', GATE_SENTINEL: 'repo checks (fix/x)' });
  assert.equal(config.sentinel, 'repo checks (fix/x)');
  assert.equal(config.family, 'repo checks');
  assert.equal(config.baseRef, 'fix/x');
});

test('readConfig falls back to GITHUB_REPOSITORY and rejects a malformed repo', () => {
  const { REPO, ...rest } = ENV;
  assert.equal(readConfig({ ...rest, GITHUB_REPOSITORY: 'a/b' }).repo, 'a/b');
  assert.equal(readConfig({ ...ENV, REPO: 'quentingimenez/schuss' }).repo, 'quentingimenez/schuss');
  for (const repo of ['o', 'o/r/x', '/r', 'o/']) {
    assert.throws(() => readConfig({ ...ENV, REPO: repo }), /REPO must be owner\/name/);
  }
});

test('readConfig applies the defaults', () => {
  const required = Object.fromEntries(REQUIRED.map((name) => [name, ENV[name]]));
  const config = readConfig(required);
  assert.equal(config.prNumber, 14);
  assert.equal(config.headSha, 'sha');
  assert.equal(config.baseRef, 'main');
  assert.equal(config.sentinel, SENTINEL);
  assert.equal(config.family, 'repo checks');
  assert.equal(config.checkName, 'ci-gate');
  assert.equal(config.checkApp, 'github-actions');
  assert.equal(config.timeoutMs, 3_300_000);
  assert.equal(config.pollMs, 15_000);
  assert.equal(config.stabilityMs, 60_000);
  assert.equal(config.staleGraceMs, 60_000);
});

test('readConfig accepts positive integers and rejects anything else', () => {
  assert.equal(readConfig({ ...ENV, GATE_POLL_SECONDS: '1' }).pollMs, 1000);
  assert.equal(readConfig({ ...ENV, GATE_POLL_SECONDS: '' }).pollMs, 15_000);
  assert.equal(readConfig({ ...ENV, GATE_STALE_GRACE_SECONDS: '7' }).staleGraceMs, 7000);
  const waits = ['TIMEOUT', 'POLL', 'STABILITY', 'STALE_GRACE'].map((w) => `GATE_${w}_SECONDS`);
  for (const name of ['PR_NUMBER', ...waits]) {
    for (const value of ['0', '-1', '1.5', 'abc']) {
      assert.throws(() => readConfig({ ...ENV, [name]: value }), {
        name: 'GateError',
        message: `${name} must be a positive integer, got "${value}"`,
      });
    }
  }
});

test('refuses to run without fetch', async () => {
  // `null`, not `undefined`: an undefined argument would pick up the default, the real fetch.
  await assert.rejects(runGate({ env: ENV, fetchImpl: null, log: () => {} }), /fetch is unavailable/);
});

test('lists every failing check, one per line', async () => {
  const pages = [
    {
      total_count: 3,
      check_runs: [run(SENTINEL), run('fmt', 'completed', 'failure'), run('clippy', 'completed', 'cancelled')],
    },
  ];
  await assert.rejects(gate(pages), {
    message: 'ci-gate: 2 failing check(s):\n- fmt (failure)\n- clippy (cancelled)',
  });
});

function pagedFetch(total, requested) {
  return async (input) => {
    const page = Number(new URL(input).searchParams.get('page'));
    requested.push(page);
    const runs = Array.from({ length: 100 }, (_, i) => run(`job ${page}-${i}`));
    if (page === 1) runs[0] = run(SENTINEL);
    if (page === 10) runs[99] = run('last job', 'completed', 'failure');
    return json({ total_count: total, check_runs: runs });
  };
}

test('reads all ten pages of 1000 check runs', async () => {
  // The failure sits on page 10: the gate must read that far to see it.
  const requested = [];
  const { now, sleep } = clock();

  await assert.rejects(
    runGate({ env: ENV, fetchImpl: pagedFetch(1000, requested), now, sleep, log: () => {} }),
    /- last job \(failure\)/,
  );
  assert.deepEqual(requested, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
});

test('fails rather than skip the check runs beyond the tenth page', async () => {
  const requested = [];
  const { now, sleep } = clock();

  await assert.rejects(runGate({ env: ENV, fetchImpl: pagedFetch(1001, requested), now, sleep, log: () => {} }), {
    name: 'GateError',
    message: 'ci-gate: 1001 check runs, more than the 1000 the gate can read',
  });
  assert.deepEqual(requested, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
});

test('stops paging at an empty page, even when total_count announces more', async () => {
  const requested = [];
  const sentinel = run(SENTINEL);
  const fetchImpl = async (input) => {
    const page = Number(new URL(input).searchParams.get('page'));
    requested.push(page);
    return json({ total_count: 150, check_runs: page === 1 ? [sentinel] : [] });
  };
  const { now, sleep } = clock();

  const result = await runGate({ env: ENV, fetchImpl, now, sleep, log: () => {} });

  assert.deepEqual(names(result), [SENTINEL]);
  assert.deepEqual(requested, [1, 2, 1, 2, 1, 2]);
});

test('counts no check run when the answer has no check_runs field', async () => {
  const logs = [];
  const { now, sleep } = clock();
  const fetchImpl = async () => json({ total_count: 0 });

  await assert.rejects(
    runGate({ env: { ...ENV, GATE_TIMEOUT_SECONDS: '2' }, fetchImpl, now, sleep, log: (m) => logs.push(m) }),
    { message: 'ci-gate timeout after 2 s: sentinel "repo checks (main)" missing' },
  );
  assert.deepEqual(logs, ['ci-gate: waiting for the sentinel "repo checks (main)" (0 check(s))']);
});

test('handles a check run that carries no app', async () => {
  const bare = { id: 9001, name: 'ci-gate', status: 'completed', conclusion: 'success' };
  const pages = [{ total_count: 2, check_runs: [run(SENTINEL), bare] }];

  assert.deepEqual(names(await gate(pages)), ['ci-gate', SENTINEL]);
});

test('stays stable when the API lists the same runs in another order', async () => {
  const c = clock();
  const ok = run(SENTINEL);
  const fmt = run('fmt');
  const pages = [
    { total_count: 2, check_runs: [ok, fmt] },
    { total_count: 2, check_runs: [fmt, ok] },
    { total_count: 2, check_runs: [ok, fmt] },
  ];
  const result = await runGate({ env: ENV, fetchImpl: makeFetch(pages), now: c.now, sleep: c.sleep, log: () => {} });

  assert.equal(result.elapsedMs, 2000);
});

test('restarts the stability window when a check is re-run under the same name', async () => {
  const c = clock();
  const ok = run(SENTINEL);
  const first = run('fmt');
  const rerun = run('fmt');
  const pages = [
    { total_count: 2, check_runs: [ok, first] },
    { total_count: 2, check_runs: [ok, first] },
    { total_count: 2, check_runs: [ok, rerun] },
  ];
  const result = await runGate({ env: ENV, fetchImpl: makeFetch(pages), now: c.now, sleep: c.sleep, log: () => {} });

  assert.equal(result.elapsedMs, 4000);
});

test('reports its progress at most every 30 s, with what it waits for', async () => {
  const logs = [];
  const c = clock();
  const ok = run(SENTINEL);
  const testRun = run('test', 'in_progress', null);
  const buildRun = run('build', 'queued', null);
  const fetchImpl = async () => {
    const t = c.now() - EPOCH;
    if (t <= 31_000) return json({ total_count: 0, check_runs: [] });
    if (t <= 61_000) return json({ total_count: 3, check_runs: [ok, testRun, buildRun] });
    const done = { status: 'completed', conclusion: 'success' };
    return json({ total_count: 3, check_runs: [ok, { ...testRun, ...done }, { ...buildRun, ...done }] });
  };
  const log = (message) => logs.push(`${(c.now() - EPOCH) / 1000} s ${message}`);

  const result = await runGate({ env: { ...ENV, GATE_TIMEOUT_SECONDS: '600' }, fetchImpl, now: c.now, sleep: c.sleep, log });

  assert.equal(result.elapsedMs, 64_000);
  assert.deepEqual(logs, [
    '0 s ci-gate: waiting for the sentinel "repo checks (main)" (0 check(s))',
    '30 s ci-gate: waiting for the sentinel "repo checks (main)" (0 check(s))',
    '60 s ci-gate: 2 check(s) running (test:in_progress, build:queued)',
    '64 s ci-gate: OK, 3 PR check(s) completed and stable',
  ]);
});

test('reports the stability wait, then the verdict', async () => {
  const logs = [];
  const c = clock();
  const pages = [{ total_count: 2, check_runs: [run(SENTINEL), run('fmt')] }];

  await runGate({ env: ENV, fetchImpl: makeFetch(pages), now: c.now, sleep: c.sleep, log: (m) => logs.push(m) });

  assert.deepEqual(logs, [
    'ci-gate: 2 check(s) completed, waiting for stability',
    'ci-gate: OK, 2 PR check(s) completed and stable',
  ]);
});

test('names every check still running at the timeout, but not itself', async () => {
  const pending = [run('ci-gate', 'in_progress', null), run('test', 'in_progress', null), run('build', 'queued', null)];
  const pages = [{ total_count: 4, check_runs: [run(SENTINEL), ...pending] }];

  await assert.rejects(gate(pages, { ...ENV, GATE_TIMEOUT_SECONDS: '3' }), {
    message: 'ci-gate timeout after 3 s: checks still running: test (in_progress), build (queued)',
  });
});

test('says that the sentinel is missing at the timeout, even when other checks run', async () => {
  const pages = [{ total_count: 1, check_runs: [run('fmt', 'in_progress', null)] }];

  await assert.rejects(gate(pages, { ...ENV, GATE_TIMEOUT_SECONDS: '3' }), {
    message: 'ci-gate timeout after 3 s: sentinel "repo checks (main)" missing',
  });
});

test('says that none is running when the timeout falls in the stability window', async () => {
  const pages = [{ total_count: 1, check_runs: [run(SENTINEL)] }];

  await assert.rejects(gate(pages, { ...ENV, GATE_TIMEOUT_SECONDS: '3', GATE_STABILITY_SECONDS: '10' }), {
    message: 'ci-gate timeout after 3 s: checks still running: none',
  });
});

test('explains a timeout whose last listing fails', async () => {
  let call = 0;
  const c = clock();
  const fetchImpl = async () => {
    call += 1;
    if (call === 1) return json({ total_count: 0, check_runs: [] });
    return new Response('nope', { status: 403, statusText: 'Forbidden' });
  };

  await assert.rejects(
    runGate({ env: { ...ENV, GATE_TIMEOUT_SECONDS: '1' }, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} }),
    {
      message:
        'ci-gate timeout after 1 s: could not list the check runs (GitHub API 403 Forbidden for ' +
        `${CHECK_RUNS_PATH}?per_page=100&filter=latest&page=1: nope)`,
    },
  );
});

test('quotes at most 300 characters of an error body, and nothing when it is empty or unreadable', async () => {
  const unreadable = { ok: false, status: 404, statusText: 'Not Found', text: async () => Promise.reject(new Error('reset')) };
  const cases = [
    [() => new Response('x'.repeat(400), { status: 404, statusText: 'Not Found' }), `: ${'x'.repeat(300)}`],
    [() => new Response('', { status: 404, statusText: 'Not Found' }), ''],
    [() => unreadable, ''],
  ];
  for (const [answer, suffix] of cases) {
    const { now, sleep } = clock();
    await assert.rejects(runGate({ env: ENV, fetchImpl: async () => answer(), now, sleep, log: () => {} }), {
      message: `GitHub API 404 Not Found for ${CHECK_RUNS_PATH}?per_page=100&filter=latest&page=1${suffix}`,
    });
  }
});

test('defaultSleep waits for the given time', { timeout: 2000 }, async () => {
  const started = performance.now();
  await defaultSleep(40);
  const elapsed = performance.now() - started;
  assert.ok(elapsed >= 35, `waited ${elapsed} ms`);
});

test('runs on the real clock when no clock is given', { timeout: 10_000 }, async () => {
  const pages = [{ total_count: 1, check_runs: [run(SENTINEL)] }];
  const result = await runGate({ env: { ...ENV, GATE_STABILITY_SECONDS: '1' }, fetchImpl: makeFetch(pages), log: () => {} });

  assert.deepEqual(names(result), [SENTINEL]);
  assert.ok(result.elapsedMs >= 990 && result.elapsedMs < 5000, `elapsed ${result.elapsedMs} ms`);
});

test('main prints the verdict and returns 0 when the gate passes', async () => {
  const out = [];
  const err = [];
  const c = clock();
  const pages = [{ total_count: 1, check_runs: [run(SENTINEL)] }];

  const code = await main({
    env: ENV,
    fetchImpl: makeFetch(pages),
    now: c.now,
    sleep: c.sleep,
    log: (m) => out.push(m),
    error: (m) => err.push(m),
  });

  assert.equal(code, 0);
  assert.deepEqual(out, [
    'ci-gate: 1 check(s) completed, waiting for stability',
    'ci-gate: OK, 1 PR check(s) completed and stable',
    'ci-gate: 1 check(s) verified in 2 s',
  ]);
  assert.deepEqual(err, []);
});

test('main prints a gate error without its stack and returns 1', async () => {
  const err = [];
  const code = await main({ env: {}, log: () => {}, error: (m) => err.push(m) });

  assert.equal(code, 1);
  assert.deepEqual(err, [MISSING_ALL]);
});

test('main prints the stack of an unexpected error', async () => {
  const err = [];
  const c = clock();
  const fetchImpl = async () => {
    throw new TypeError('network down');
  };

  const code = await main({ env: ENV, fetchImpl, now: c.now, sleep: c.sleep, log: () => {}, error: (m) => err.push(m) });

  assert.equal(code, 1);
  assert.equal(err.length, 1);
  assert.match(err[0], /^TypeError: network down\n\s+at /);
});

test('main prints a thrown value that is not an error as text', async () => {
  for (const [value, text] of [
    ['boom', 'boom'],
    [null, 'null'],
  ]) {
    const err = [];
    const c = clock();
    const fetchImpl = async () => {
      throw value;
    };

    const code = await main({ env: ENV, fetchImpl, now: c.now, sleep: c.sleep, log: () => {}, error: (m) => err.push(m) });

    assert.equal(code, 1);
    assert.deepEqual(err, [text]);
  }
});

test('the command line runs the gate and exits with 1 on an error', () => {
  const script = fileURLToPath(new URL('../gate.mjs', import.meta.url));
  // Keeps the rest of the environment (the mutation tool passes the active mutant through it).
  const cleared = Object.fromEntries(REQUIRED.map((name) => [name, '']));
  const env = { ...process.env, ...cleared, GITHUB_REPOSITORY: '' };
  const result = spawnSync(process.execPath, [script], { env, encoding: 'utf8' });

  assert.equal(result.status, 1);
  assert.equal(result.stdout, '');
  assert.equal(result.stderr, `${MISSING_ALL}\n`);
});

test('does not take a repo checks run from another app for the sentinel', async () => {
  const pages = [{ total_count: 1, check_runs: [run(SENTINEL, 'completed', 'success', 'other-app')] }];

  await assert.rejects(gate(pages, { ...ENV, GATE_TIMEOUT_SECONDS: '3' }), {
    message: 'ci-gate timeout after 3 s: sentinel "repo checks (main)" missing',
  });
});

test('does not take a near-miss name for the sentinel', async () => {
  const nearMisses = [
    run('repo checks (fix/x)'),
    run('repo checks'),
    run('repo checks (main) (x)'),
  ];
  const env = { ...ENV, GATE_TIMEOUT_SECONDS: '3', GATE_STALE_GRACE_SECONDS: '60' };

  await assert.rejects(gate([{ total_count: 3, check_runs: nearMisses }], env), {
    message: 'ci-gate timeout after 3 s: sentinel "repo checks (main)" missing',
  });
});

function limited(status, headers, body = '{"message":"API rate limit exceeded"}') {
  return new Response(body, { status, statusText: 'Limited', headers });
}

test('waits until the rate limit resets, then goes on', async () => {
  const c = clock();
  let call = 0;
  const sentinel = run(SENTINEL);
  const fetchImpl = async () => {
    call += 1;
    if (call === 1) {
      const reset = String((c.now() + 60_000) / 1000);
      return limited(403, { 'x-ratelimit-remaining': '0', 'x-ratelimit-reset': reset });
    }
    return json({ total_count: 1, check_runs: [sentinel] });
  };

  const env = { ...ENV, GATE_TIMEOUT_SECONDS: '600' };
  const result = await runGate({ env, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} });

  assert.deepEqual(names(result), [SENTINEL]);
  assert.equal(c.sleeps[0], 61_000);
});

test('waits for the retry-after of a 429 or a 403', async () => {
  for (const status of [429, 403]) {
    const c = clock();
    let call = 0;
    const sentinel = run(SENTINEL);
    const fetchImpl = async () => {
      call += 1;
      if (call === 1) return limited(status, { 'retry-after': '5' });
      return json({ total_count: 1, check_runs: [sentinel] });
    };

    await runGate({ env: ENV, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} });

    assert.equal(c.sleeps[0], 5000, `after a ${status}`);
  }
});

test('fails at once when the rate limit resets after the timeout', async () => {
  const c = clock();
  let call = 0;
  const fetchImpl = async () => {
    call += 1;
    return limited(403, { 'x-ratelimit-remaining': '0', 'x-ratelimit-reset': String((c.now() + 3_600_000) / 1000) });
  };

  await assert.rejects(runGate({ env: ENV, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} }), {
    name: 'GateError',
    message:
      `GitHub API 403 Limited for ${CHECK_RUNS_PATH}?per_page=100&filter=latest&page=1: ` +
      '{"message":"API rate limit exceeded"} (rate limited for 3601 s, past the timeout of the gate)',
  });
  assert.equal(call, 1);
  assert.deepEqual(c.sleeps, []);
});

test('waits one minute after a secondary rate limit that gives no time', async () => {
  const c = clock();
  let call = 0;
  const sentinel = run(SENTINEL);
  const fetchImpl = async () => {
    call += 1;
    if (call === 1) {
      return limited(403, { 'x-ratelimit-remaining': '12' }, '{"message":"You have exceeded a secondary rate limit."}');
    }
    return json({ total_count: 1, check_runs: [sentinel] });
  };

  const env = { ...ENV, GATE_TIMEOUT_SECONDS: '600' };
  await runGate({ env, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} });

  assert.equal(c.sleeps[0], 60_000);
});

test('does not retry a 403 that is not a rate limit', async () => {
  const c = clock();
  let call = 0;
  const fetchImpl = async () => {
    call += 1;
    return limited(
      403,
      { 'x-ratelimit-remaining': '12', 'x-ratelimit-reset': String(c.now() / 1000 + 60) },
      '{"message":"Resource not accessible by integration"}',
    );
  };

  await assert.rejects(runGate({ env: ENV, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} }), {
    name: 'GateError',
    message:
      `GitHub API 403 Limited for ${CHECK_RUNS_PATH}?per_page=100&filter=latest&page=1: ` +
      '{"message":"Resource not accessible by integration"}',
  });
  assert.equal(call, 1);
});

test('waits one minute when no request is left but the reset time is missing', async () => {
  const c = clock();
  let call = 0;
  const sentinel = run(SENTINEL);
  const fetchImpl = async () => {
    call += 1;
    if (call === 1) return limited(403, { 'x-ratelimit-remaining': '0' });
    return json({ total_count: 1, check_runs: [sentinel] });
  };

  const env = { ...ENV, GATE_TIMEOUT_SECONDS: '600' };
  await runGate({ env, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} });

  assert.equal(c.sleeps[0], 60_000);
});

test('waits for a rate limit that ends exactly at the timeout', async () => {
  const c = clock();
  let call = 0;
  const sentinel = run(SENTINEL);
  const fetchImpl = async () => {
    call += 1;
    if (call === 1) return limited(429, { 'retry-after': '600' });
    return json({ total_count: 1, check_runs: [sentinel] });
  };

  const env = { ...ENV, GATE_TIMEOUT_SECONDS: '600' };
  await assert.rejects(runGate({ env, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} }), /^GateError: ci-gate timeout after 601 s/);
  assert.equal(c.sleeps[0], 600_000);
});

test('gives up after three rate-limited attempts, without a fourth wait', async () => {
  const c = clock();
  let call = 0;
  const fetchImpl = async () => {
    call += 1;
    return limited(429, { 'retry-after': '1' });
  };

  await assert.rejects(runGate({ env: ENV, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} }), /GitHub API 429/);
  assert.equal(call, 3);
  assert.deepEqual(c.sleeps, [1000, 1000]);
});

test('does not take a repo checks run without an app for the sentinel', async () => {
  const appless = { ...run(SENTINEL), app: null };

  await assert.rejects(gate([{ total_count: 1, check_runs: [appless] }], { ...ENV, GATE_TIMEOUT_SECONDS: '3' }), {
    message: 'ci-gate timeout after 3 s: sentinel "repo checks (main)" missing',
  });
});

function tagged(body, etag) {
  return new Response(JSON.stringify(body), { status: 200, headers: { etag } });
}

test('asks again with the ETag and reuses the runs on a 304', async () => {
  const c = clock();
  const sentinel = run(SENTINEL);
  const sent = [];
  const fetchImpl = async (input, init) => {
    sent.push(init.headers['if-none-match']);
    if (sent.length === 1) return tagged({ total_count: 1, check_runs: [sentinel] }, 'W/"abc"');
    if (init.headers['if-none-match'] === 'W/"abc"') return new Response(null, { status: 304 });
    throw new Error('expected a conditional request');
  };

  const result = await runGate({ env: ENV, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} });

  assert.deepEqual(names(result), [SENTINEL]);
  assert.equal(sent[0], undefined);
  assert.ok(sent.length >= 3, `${sent.length} request(s)`);
  assert.deepEqual(new Set(sent.slice(1)), new Set(['W/"abc"']));
});

test('keeps one ETag per page', async () => {
  const c = clock();
  const first = Array.from({ length: 100 }, (_, i) => run(i === 0 ? SENTINEL : `job ${i}`));
  const second = [run('last')];
  const sent = [];
  const fetchImpl = async (input, init) => {
    const page = new URL(input).searchParams.get('page');
    const tag = init.headers['if-none-match'];
    sent.push(`${page}:${tag}`);
    if (tag === `"p${page}"`) return new Response(null, { status: 304 });
    return tagged({ total_count: 101, check_runs: page === '1' ? first : second }, `"p${page}"`);
  };

  const result = await runGate({ env: ENV, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} });

  assert.equal(result.runs.length, 101);
  assert.deepEqual(sent.slice(0, 4), ['1:undefined', '2:undefined', '1:"p1"', '2:"p2"']);
});

test('fails on a 304 it did not ask for', async () => {
  const c = clock();
  const fetchImpl = async () => new Response(null, { status: 304, statusText: 'Not Modified' });

  await assert.rejects(runGate({ env: ENV, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} }), {
    name: 'GateError',
    message: `GitHub API 304 Not Modified for ${CHECK_RUNS_PATH}?per_page=100&filter=latest&page=1`,
  });
});

test('uses a fresh answer rather than the cached one', async () => {
  const c = clock();
  const running = run(SENTINEL, 'in_progress', null);
  const done = { ...running, status: 'completed', conclusion: 'success' };
  let call = 0;
  const fetchImpl = async () => {
    call += 1;
    return call === 1
      ? tagged({ total_count: 1, check_runs: [running] }, '"v1"')
      : tagged({ total_count: 1, check_runs: [done] }, '"v2"');
  };

  const result = await runGate({ env: ENV, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} });

  assert.deepEqual(result.runs, [done]);
});

test('sends no ETag when the answer had none', async () => {
  const calls = [];
  const { now, sleep } = clock();
  const fetchImpl = makeFetch([{ total_count: 1, check_runs: [run(SENTINEL)] }], calls);

  await runGate({ env: ENV, fetchImpl, now, sleep, log: () => {} });

  assert.ok(calls.length >= 3, `${calls.length} request(s)`);
  for (const { init } of calls) assert.equal('if-none-match' in init.headers, false);
});

test('reads the PR once, before the check runs', async () => {
  const calls = [];
  const { now, sleep } = clock();
  const fetchImpl = makeFetch([{ total_count: 1, check_runs: [run(SENTINEL)] }], calls);

  await runGateOn({ env: ENV, fetchImpl, now, sleep, log: () => {} });

  const paths = calls.map((call) => call.url.pathname);
  assert.equal(paths[0], PR_PATH);
  assert.equal(paths.filter((path) => path === PR_PATH).length, 1);
  assert.ok(paths.length >= 3, `${paths.length} request(s)`);
});

// A rerun of an old ci-gate run keeps the event of its first run: the head and the base it was
// started for. The PR, read when the gate starts, says whether they are still those of the PR.
for (const [what, pr, state] of [
  ['base', { ...LIVE_PR, base: { ref: 'develop' } }, 'sha on develop'],
  ['head', { ...LIVE_PR, head: { sha: 'newer' } }, 'newer on main'],
]) {
  test(`fails a stale run whose PR has another ${what} now, before reading any check`, async () => {
    const calls = [];
    const { now, sleep } = clock();
    const fetchImpl = makeFetch([{ total_count: 1, check_runs: [run(SENTINEL)] }], calls, pr);

    await assert.rejects(runGateOn({ env: ENV, fetchImpl, now, sleep, log: () => {} }), {
      name: 'GateError',
      message:
        `ci-gate: stale run, started for sha on main while the PR is now at ${state} (a rerun ` +
        `keeps the event of its first run). Rebase the branch on ${pr.base.ref} and push: the ` +
        'CI runs again for it.',
    });
    assert.deepEqual(calls.map((call) => call.url.pathname), [PR_PATH]);
  });
}

// After a change of base, the checks of the commit carry the sentinel of the old base. A push
// makes GitHub create the one of the new base a few seconds later: the gate waits that long.
test('fails at the end of the grace when only the sentinels of other bases are there', async () => {
  const c = clock();
  const runs = [run('repo checks (fix/x)'), run('fmt'), run('repo checks (dev)')];
  const env = { ...ENV, GATE_STALE_GRACE_SECONDS: '3' };
  const fetchImpl = makeFetch([{ total_count: 3, check_runs: runs }]);

  await assert.rejects(runGate({ env, fetchImpl, now: c.now, sleep: c.sleep, log: () => {} }), {
    name: 'GateError',
    message:
      'ci-gate: sentinel "repo checks (main)" missing, and the checks of this commit ran for ' +
      'another base: repo checks (fix/x), repo checks (dev). Rebase the branch on main and push: ' +
      'the CI runs again for it.',
  });
  // Still waiting at 2 s, failed at 3 s: three polls of 1 s.
  assert.deepEqual(c.sleeps, [1000, 1000, 1000]);
});

test('waits for the sentinel of the new base until the end of the grace', async () => {
  const old = run('repo checks (fix/x)');
  const pages = [
    { total_count: 1, check_runs: [old] },
    { total_count: 1, check_runs: [old] },
    { total_count: 1, check_runs: [old] },
    // At 3 s, the end of the grace.
    { total_count: 2, check_runs: [old, run(SENTINEL)] },
  ];

  const result = await gate(pages, { ...ENV, GATE_STALE_GRACE_SECONDS: '3' });

  assert.deepEqual(names(result), ['repo checks (fix/x)', SENTINEL]);
});

test('does not fail fast without the sentinel of another base', async () => {
  const nearMisses = [
    run('test (ubuntu-latest)'),
    run('repo checks (dev) lint'),
    run('repo checks (dev)', 'completed', 'success', 'other-app'),
    { ...run('repo checks (dev)'), app: null },
  ];
  const env = { ...ENV, GATE_TIMEOUT_SECONDS: '3', GATE_STALE_GRACE_SECONDS: '1' };

  await assert.rejects(gate([{ total_count: 4, check_runs: nearMisses }], env), {
    message: 'ci-gate timeout after 3 s: sentinel "repo checks (main)" missing',
  });
});
