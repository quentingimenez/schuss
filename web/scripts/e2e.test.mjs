import { spawnSync } from 'node:child_process';
import { createServer } from 'node:net';
import { resolve } from 'node:path';
import { describe, expect, test } from 'vitest';

import { activeMutant, noted, scratch, standIns, stdout } from '../tests/stand-ins.mjs';
import { freePort, main } from './e2e.mjs';

const SCRIPT = resolve(import.meta.dirname, 'e2e.mjs');

// Listens on `port` of the loopback; resolves to the server, rejects when the port is taken.
function listen(port) {
  return new Promise((done, fail) => {
    const server = createServer();
    server.once('error', fail);
    server.listen(port, '127.0.0.1', () => done(server));
  });
}

test('freePort gives a port of the loopback that nothing listens on, never a taken one', async () => {
  // The port of the other run is still taken, by its preview server, when this run picks one.
  const taken = await listen(await freePort());
  try {
    const port = await freePort();
    expect(port).toBeGreaterThan(0);
    expect(port).not.toBe(taken.address().port);
    const server = await listen(port);
    await new Promise((done) => server.close(done));
  } finally {
    await new Promise((done) => taken.close(done));
  }
});

// A vite and a playwright on the PATH, each of which does what VITE_DOES or PLAYWRIGHT_DOES says:
// pass, fail with 3, or stop on a signal.
const STAND_INS = Object.fromEntries(
  ['vite', 'playwright'].map((name) => [
    name,
    `echo 'output of ${name}'
case "$${name.toUpperCase()}_DOES" in
  fail) exit 3 ;;
  stop) kill -TERM $$ ;;
esac`,
  ]),
);

function setup(does = {}) {
  const cwd = scratch();
  const bin = standIns(STAND_INS);
  const env = { PATH: `${bin}:${process.env.PATH ?? ''}`, VITE_DOES: 'pass', ...does };
  const lines = [];
  const go = (args) => main({ args, cwd, env, log: (line) => lines.push(line), port: () => 4321 });
  return { bin, cwd, go, lines };
}

describe('main', () => {
  test('builds the app, then runs Playwright with its arguments on a free port', async () => {
    const { bin, cwd, go, lines } = setup();
    expect(await go(['-g', 'Givre light'])).toBe(0);
    expect(noted(bin, 'vite', 'calls')).toEqual(['build']);
    expect(noted(bin, 'vite', 'cwd')).toEqual([cwd]);
    expect(noted(bin, 'vite', 'port')).toEqual(['']);
    expect(noted(bin, 'playwright', 'calls')).toEqual(['test -g Givre light']);
    expect(noted(bin, 'playwright', 'cwd')).toEqual([cwd]);
    expect(noted(bin, 'playwright', 'port')).toEqual(['4321']);
    // The output of each step goes through, as it comes.
    expect(noted(bin, 'vite', 'stdout')).toEqual([stdout()]);
    expect(noted(bin, 'playwright', 'stdout')).toEqual([stdout()]);
    expect(lines).toEqual([]);
  });

  test('gives Playwright the arguments that follow the path of the script', async () => {
    const { bin, go } = setup();
    const argv = process.argv;
    process.argv = [process.execPath, SCRIPT, '--project', 'mobile'];
    try {
      expect(await go(undefined)).toBe(0);
    } finally {
      process.argv = argv;
    }
    expect(noted(bin, 'playwright', 'calls')).toEqual(['test --project mobile']);
  });

  test('stops when the build fails, and never tests an old build', async () => {
    const { bin, go, lines } = setup({ VITE_DOES: 'fail' });
    expect(await go([])).toBe(3);
    expect(noted(bin, 'playwright', 'calls')).toBeNull();
    expect(lines).toEqual(['e2e: vite failed: exit code 3']);
  });

  test('fails as Playwright does', async () => {
    const { go, lines } = setup({ PLAYWRIGHT_DOES: 'fail' });
    expect(await go([])).toBe(3);
    expect(lines).toEqual(['e2e: playwright failed: exit code 3']);
  });

  test('fails when a signal stops a step', async () => {
    const build = setup({ VITE_DOES: 'stop' });
    expect(await build.go([])).toBe(1);
    expect(build.lines).toEqual(['e2e: vite failed: SIGTERM']);
    const tests = setup({ PLAYWRIGHT_DOES: 'stop' });
    expect(await tests.go([])).toBe(1);
    expect(tests.lines).toEqual(['e2e: playwright failed: SIGTERM']);
  });

  test('fails when a step cannot start', async () => {
    const lines = [];
    const code = await main({
      args: [],
      cwd: scratch(),
      env: { PATH: scratch() },
      log: (line) => lines.push(line),
    });
    expect(code).toBe(2);
    expect(lines).toEqual([expect.stringMatching(/^e2e: could not start vite: .*ENOENT/)]);
  });
});

test('the command builds, then runs Playwright with its own arguments on a free port', () => {
  const bin = standIns(STAND_INS);
  const cwd = scratch();
  const run = spawnSync(process.execPath, [SCRIPT, '--project', 'mobile'], {
    cwd,
    env: { PATH: `${bin}:${process.env.PATH ?? ''}`, PLAYWRIGHT_DOES: 'fail', ...activeMutant() },
    encoding: 'utf8',
  });
  expect(run.stdout).toBe('output of vite\noutput of playwright\n');
  expect(run.stderr).toBe('e2e: playwright failed: exit code 3\n');
  expect(run.status).toBe(3);
  expect(noted(bin, 'playwright', 'calls')).toEqual(['test --project mobile']);
  expect(Number(noted(bin, 'playwright', 'port')?.[0])).toBeGreaterThan(0);
});

test('importing the script runs nothing', () => {
  expect(process.exitCode).toBeUndefined();
});
