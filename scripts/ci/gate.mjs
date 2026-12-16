#!/usr/bin/env node
// CI aggregator for pull requests, ported from LiveChat.
//
// Why: the `main` ruleset can only require named checks. Lane workflows are path-filtered, so
// requiring them directly would block the PRs that do not touch their paths. This gate runs on
// every PR, waits for the check runs actually created for the head commit, and publishes the
// single `ci-gate` check that the ruleset requires.
//
// Rules:
// - the gate's own check is left out (it would wait for itself);
// - the sentinel check (`repo checks (<base>)`) must be present: that workflow runs on every
//   PR, so it proves the CI check runs were created, and its name carries the base branch they
//   ran for;
// - a completed check concluded `failure`, `cancelled`, `timed_out`, `action_required` or
//   `stale` fails the gate; `success`, `neutral` and `skipped` pass;
// - the gate waits for a stability window with no new check before concluding, so it does not
//   miss a job created a little after the others (a job that `needs` another only appears
//   when that one ends).

const API = 'https://api.github.com';
const OK_CONCLUSIONS = new Set(['success', 'neutral', 'skipped']);
const DEFAULT_SENTINEL = 'repo checks';
const DEFAULT_CHECK_NAME = 'ci-gate';
const DEFAULT_CHECK_APP = 'github-actions';
const ATTEMPTS = 3;
const MAX_PAGES = 10;
const PROGRESS_EVERY_MS = 30_000;

export class GateError extends Error {
  constructor(message, details = {}) {
    super(message);
    this.name = 'GateError';
    this.details = details;
  }
}

function positiveInt(value, fallback, name) {
  if (value === undefined || value === '') return fallback;
  const parsed = Number(value);
  if (!Number.isInteger(parsed) || parsed <= 0) {
    throw new GateError(`${name} must be a positive integer, got ${JSON.stringify(value)}`);
  }
  return parsed;
}

export function readConfig(env = process.env) {
  const repo = env.REPO || env.GITHUB_REPOSITORY;
  const headSha = env.PR_HEAD_SHA;
  const token = env.GITHUB_TOKEN;
  const missing = [];
  if (!repo) missing.push('REPO');
  if (!headSha) missing.push('PR_HEAD_SHA');
  if (!token) missing.push('GITHUB_TOKEN');
  if (missing.length > 0) {
    throw new GateError(`missing environment variables: ${missing.join(', ')}`);
  }
  if (!/^[^/]+\/[^/]+$/.test(repo)) {
    throw new GateError(`REPO must be owner/name, got ${JSON.stringify(repo)}`);
  }
  return {
    repo,
    headSha,
    token,
    sentinel: env.GATE_SENTINEL || DEFAULT_SENTINEL,
    checkName: env.GATE_CHECK_NAME || DEFAULT_CHECK_NAME,
    checkApp: env.GATE_CHECK_APP || DEFAULT_CHECK_APP,
    timeoutMs: positiveInt(env.GATE_TIMEOUT_SECONDS, 3300, 'GATE_TIMEOUT_SECONDS') * 1000,
    pollMs: positiveInt(env.GATE_POLL_SECONDS, 15, 'GATE_POLL_SECONDS') * 1000,
    stabilityMs: positiveInt(env.GATE_STABILITY_SECONDS, 60, 'GATE_STABILITY_SECONDS') * 1000,
  };
}

async function requestJson(ctx, path) {
  let lastError;
  for (let attempt = 1; attempt <= ATTEMPTS; attempt += 1) {
    let response;
    const cached = ctx.etags.get(path);
    try {
      response = await ctx.fetchImpl(`${API}${path}`, {
        headers: {
          accept: 'application/vnd.github+json',
          authorization: `Bearer ${ctx.config.token}`,
          'x-github-api-version': '2022-11-28',
          'user-agent': 'schuss-ci-gate',
          ...(cached ? { 'if-none-match': cached.etag } : {}),
        },
      });
    } catch (error) {
      lastError = error;
    }
    if (response) {
      // A 304 does not count against the rate limit: polling an unchanged list is free.
      if (response.status === 304 && cached) return cached.data;
      if (response.ok) {
        const data = await response.json();
        const etag = response.headers.get('etag');
        if (etag) ctx.etags.set(path, { etag, data });
        return data;
      }
      // Stryker disable next-line ArrowFunction: equivalent, an undefined body is falsy like ''
      const body = await response.text().catch(() => '');
      lastError = new GateError(
        `GitHub API ${response.status} ${response.statusText} for ${path}${body ? `: ${body.slice(0, 300)}` : ''}`,
      );
      const waitMs = rateLimitWaitMs(response, body, ctx.now());
      if (waitMs !== null) {
        if (ctx.now() + waitMs > ctx.deadline) {
          const seconds = Math.round(waitMs / 1000);
          throw new GateError(`${lastError.message} (rate limited for ${seconds} s, past the timeout of the gate)`);
        }
        if (attempt < ATTEMPTS) {
          await ctx.sleep(waitMs);
          continue;
        }
        throw lastError;
      }
      if (response.status !== 429 && response.status < 500) throw lastError;
    }
    if (attempt < ATTEMPTS) await ctx.sleep(attempt * 1000);
  }
  throw lastError;
}

// The wait a rate-limited answer (403 or 429) asks for, as GitHub documents it: `retry-after`;
// else the `x-ratelimit-reset` time when no request is left; else one minute when the body names
// a rate limit (a secondary limit). Null when the answer is not a rate limit.
function rateLimitWaitMs(response, body, nowMs) {
  if (response.status !== 403 && response.status !== 429) return null;
  const retryAfter = Number(response.headers.get('retry-after'));
  if (retryAfter > 0) return retryAfter * 1000;
  const reset = Number(response.headers.get('x-ratelimit-reset'));
  if (response.headers.get('x-ratelimit-remaining') === '0' && reset > 0) {
    return Math.max(0, reset * 1000 - nowMs) + 1000;
  }
  return /rate limit/i.test(body) ? 60_000 : null;
}

async function listCheckRuns(ctx) {
  const runs = [];
  for (let page = 1; page <= MAX_PAGES; page += 1) {
    const data = await requestJson(
      ctx,
      `/repos/${ctx.config.repo}/commits/${ctx.config.headSha}/check-runs?per_page=100&filter=latest&page=${page}`,
    );
    const batch = data.check_runs || [];
    runs.push(...batch);
    const total = data.total_count ?? runs.length;
    if (batch.length === 0 || runs.length >= total) break;
    if (page === MAX_PAGES) {
      throw new GateError(`ci-gate: ${total} check runs, more than the ${runs.length} the gate can read`);
    }
  }
  return runs;
}

// The gate's own check, left out by name: scripts/tests/workflows.test.mjs keeps that name to the
// gate's job alone.
function isOwnCheck(run, config) {
  return run.name === config.checkName && run.app?.slug === config.checkApp;
}

function isSentinel(run, config) {
  return run.name === config.sentinel && run.app?.slug === config.checkApp;
}

// Any change in the set of check runs (a new run, a re-run, a new status) changes the key.
function checkStateKey(runs) {
  return JSON.stringify(runs.map((run) => [run.id, run.name, run.status, run.conclusion]).sort());
}

function describeFailures(runs) {
  return runs.map((run) => `- ${run.name} (${run.conclusion || 'unknown conclusion'})`).join('\n');
}

async function timeoutReason(ctx) {
  let runs;
  try {
    runs = await listCheckRuns(ctx);
  } catch (error) {
    return `could not list the check runs (${error.message})`;
  }
  const included = runs.filter((run) => !isOwnCheck(run, ctx.config));
  if (!included.some((run) => isSentinel(run, ctx.config))) {
    return `sentinel ${JSON.stringify(ctx.config.sentinel)} missing`;
  }
  const pending = included.filter((run) => run.status !== 'completed');
  return `checks still running: ${pending.map((run) => `${run.name} (${run.status})`).join(', ') || 'none'}`;
}

export function defaultSleep(ms) {
  return new Promise((resolvePromise) => setTimeout(resolvePromise, ms));
}

export async function runGate({
  env = process.env,
  fetchImpl = globalThis.fetch,
  sleep = defaultSleep,
  now = () => Date.now(),
  log = console.log,
} = {}) {
  const config = readConfig(env);
  if (typeof fetchImpl !== 'function') {
    throw new GateError('fetch is unavailable');
  }
  const startedAt = now();
  const ctx = { config, fetchImpl, sleep, now, deadline: startedAt + config.timeoutMs, etags: new Map() };
  let lastKey = null;
  let stableSince = null;
  let lastProgressAt = Number.NEGATIVE_INFINITY;

  const progress = (message) => {
    if (now() - lastProgressAt >= PROGRESS_EVERY_MS) {
      lastProgressAt = now();
      log(message);
    }
  };

  for (;;) {
    if (now() - startedAt >= config.timeoutMs) {
      const seconds = Math.round((now() - startedAt) / 1000);
      throw new GateError(`ci-gate timeout after ${seconds} s: ${await timeoutReason(ctx)}`);
    }

    const runs = await listCheckRuns(ctx);
    const included = runs.filter((run) => !isOwnCheck(run, config));

    if (!included.some((run) => isSentinel(run, config))) {
      progress(`ci-gate: waiting for the sentinel ${JSON.stringify(config.sentinel)} (${included.length} check(s))`);
      await sleep(config.pollMs);
      continue;
    }

    const failed = included.filter((run) => run.status === 'completed' && !OK_CONCLUSIONS.has(run.conclusion));
    if (failed.length > 0) {
      throw new GateError(`ci-gate: ${failed.length} failing check(s):\n${describeFailures(failed)}`, {
        runs: included,
      });
    }

    const pending = included.filter((run) => run.status !== 'completed');
    if (pending.length > 0) {
      lastKey = null;
      stableSince = null;
      progress(`ci-gate: ${pending.length} check(s) running (${pending.map((run) => `${run.name}:${run.status}`).join(', ')})`);
      await sleep(config.pollMs);
      continue;
    }

    const key = checkStateKey(included);
    if (key !== lastKey) {
      lastKey = key;
      stableSince = now();
      progress(`ci-gate: ${included.length} check(s) completed, waiting for stability`);
      await sleep(config.pollMs);
      continue;
    }
    if (now() - stableSince >= config.stabilityMs) {
      log(`ci-gate: OK, ${included.length} PR check(s) completed and stable`);
      return { runs: included, elapsedMs: now() - startedAt };
    }
    await sleep(config.pollMs);
  }
}

// The command line: prints the verdict and returns the exit code. A gate error prints its
// message alone; anything else is a bug of the gate and prints its stack.
export async function main({ env = process.env, fetchImpl, sleep, now, log = console.log, error = console.error } = {}) {
  try {
    const result = await runGate({ env, fetchImpl, sleep, now, log });
    log(`ci-gate: ${result.runs.length} check(s) verified in ${Math.round(result.elapsedMs / 1000)} s`);
    return 0;
  } catch (failure) {
    error(failure instanceof GateError ? failure.message : String(failure?.stack ?? failure));
    return 1;
  }
}

if (import.meta.main) {
  process.exitCode = await main();
}
