// The end-to-end tests: `npm run e2e [-- <arguments of playwright test>]`. It builds the app first,
// so that the tests never run against an old dist/, then picks a free port of the loopback for
// `vite preview` and gives it to Playwright as E2E_PORT: the copies of the Coder workspace share
// their network, and playwright.config.ts, which every worker loads again, reads the port there.
// Exit code: the build's when it fails, then Playwright's; 1 when a signal stops one of them; 2 when
// one cannot start.
import { spawnSync } from 'node:child_process';
import { createServer } from 'node:net';

// A port of the loopback that nothing listens on, from the system: listening on port 0, then
// closing.
export function freePort() {
  return new Promise((resolve) => {
    const server = createServer();
    // Stryker disable next-line StringLiteral: a port free on all interfaces is free on the loopback
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

// Runs `program` with `args`, its output going through; null when it passes, the reason otherwise.
function step(program, args, options) {
  const run = spawnSync(program, args, { ...options, stdio: 'inherit' });
  if (run.error) return { code: 2, why: `could not start ${program}: ${run.error.message}` };
  if (run.status === 0) return null;
  return {
    code: run.status ?? 1,
    why: `${program} failed: ${run.signal ?? `exit code ${run.status}`}`,
  };
}

export async function main({
  args = process.argv.slice(2),
  cwd = process.cwd(),
  env = process.env,
  log = console.error,
  port = freePort,
} = {}) {
  const failed =
    step('vite', ['build'], { cwd, env }) ??
    step('playwright', ['test', ...args], { cwd, env: { ...env, E2E_PORT: String(await port()) } });
  if (failed === null) return 0;
  log(`e2e: ${failed.why}`);
  return failed.code;
}

if (import.meta.main) process.exitCode = await main();
