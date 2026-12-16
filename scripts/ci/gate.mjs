#!/usr/bin/env node
// CI aggregator for pull requests, ported from LiveChat.
//
// Why: the `main` ruleset can only require named checks. Lane workflows are path-filtered, so
// requiring them directly would block the PRs that do not touch their paths. This gate runs on
// every PR, waits for the check runs actually created for the head commit, and publishes the
// single `ci-gate` check that the ruleset requires.
//
// Rules:
// - the gate reads the PR first: a rerun of an old run keeps the event of its first run, and
//   fails when the PR has another head or base now;
// - the gate's own check is left out (it would wait for itself);
// - the sentinel check (`repo checks (<base>)`) must be present: that workflow runs on every
//   PR, so it proves the CI check runs were created, and its name carries the base branch they
//   ran for. When only the sentinels of other bases are there once the grace is over, the
//   checks ran for an old base: the gate fails at once and says to rebase;
// - a completed check concluded `failure`, `cancelled`, `timed_out`, `action_required` or
//   `stale` fails the gate; `success`, `neutral` and `skipped` pass;
// - the gate waits for a stability window with no new check before concluding, so it does not
//   miss a job created a little after the others (a job that `needs` another only appears
//   when that one ends).

const API = 'https://api.github.com';
const OK_CONCLUSIONS = new Set(['success', 'neutral', 'skipped']);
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
  const required = {
    REPO: repo,
    PR_NUMBER: env.PR_NUMBER,
    PR_HEAD_SHA: env.PR_HEAD_SHA,
    PR_BASE_REF: env.PR_BASE_REF,
    GATE_SENTINEL: env.GATE_SENTINEL,
    GITHUB_TOKEN: env.GITHUB_TOKEN,
  };
  const missing = Object.keys(required).filter((name) => !required[name]);
  if (missing.length > 0) {
    throw new GateError(`missing environment variables: ${missing.join(', ')}`);
  }
  if (!/^[^/]+\/[^/]+$/.test(repo)) {
    throw new GateError(`REPO must be owner/name, got ${JSON.stringify(repo)}`);
  }
  // The sentinel is `<family> (<base>)`: the gate knows the sentinels of the other bases by it.
  const sentinel = env.GATE_SENTINEL;
  const suffix = ` (${env.PR_BASE_REF})`;
  if (!sentinel.endsWith(suffix)) {
    const [want, got] = [suffix, sentinel].map((text) => JSON.stringify(text));
    throw new GateError(`GATE_SENTINEL must end with ${want}, the base of the PR, got ${got}`);
  }
  return {
    repo,
    prNumber: positiveInt(env.PR_NUMBER, undefined, 'PR_NUMBER'),
    headSha: env.PR_HEAD_SHA,
    baseRef: env.PR_BASE_REF,
    token: env.GITHUB_TOKEN,
    sentinel,
    family: sentinel.slice(0, -suffix.length),
    checkName: env.GATE_CHECK_NAME || DEFAULT_CHECK_NAME,
    checkApp: env.GATE_CHECK_APP || DEFAULT_CHECK_APP,
    timeoutMs: positiveInt(env.GATE_TIMEOUT_SECONDS, 3300, 'GATE_TIMEOUT_SECONDS') * 1000,
    pollMs: positiveInt(env.GATE_POLL_SECONDS, 15, 'GATE_POLL_SECONDS') * 1000,
    stabilityMs: positiveInt(env.GATE_STABILITY_SECONDS, 60, 'GATE_STABILITY_SECONDS') * 1000,
    staleGraceMs: positiveInt(env.GATE_STALE_GRACE_SECONDS, 60, 'GATE_STALE_GRACE_SECONDS') * 1000,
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

// The sentinel of a run for another base: `<family> (<other base>)`.
function isOtherBaseSentinel(run, config) {
  const { name, app } = run;
  const family = `${config.family} (`;
  return app?.slug === config.checkApp && name.startsWith(family) && name.endsWith(')');
}

// A rerun of an old run keeps the event of its first run, so its head and base may no longer be
// those of the PR: its checks would then prove nothing for the PR as it is.
async function checkLivePr(ctx) {
  const { repo, prNumber, headSha, baseRef } = ctx.config;
  const pr = await requestJson(ctx, `/repos/${repo}/pulls/${prNumber}`);
  if (pr.head.sha !== headSha || pr.base.ref !== baseRef) {
    throw new GateError(
      `ci-gate: stale run, started for ${headSha} on ${baseRef} while the PR is now at ` +
        `${pr.head.sha} on ${pr.base.ref} (a rerun keeps the event of its first run). Rebase the ` +
        `branch on ${pr.base.ref} and push: the CI runs again for it.`,
    );
  }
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
  await checkLivePr(ctx);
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
      // GitHub creates the sentinel of the current base a few seconds after a push: the grace
      // leaves it that time before the sentinels of other bases count.
      const others = included.filter((run) => isOtherBaseSentinel(run, config));
      if (others.length > 0 && now() - startedAt >= config.staleGraceMs) {
        const names = others.map((run) => run.name).join(', ');
        throw new GateError(
          `ci-gate: sentinel ${JSON.stringify(config.sentinel)} missing, and the checks of this ` +
            `commit ran for another base: ${names}. Rebase the branch on ${config.baseRef} and ` +
            'push: the CI runs again for it.',
        );
      }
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
