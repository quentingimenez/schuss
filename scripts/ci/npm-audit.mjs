#!/usr/bin/env node
// Audit of the npm dependencies of the repository, run by the repo checks and by
// `cargo xtask verify`.
//
// Why a script: `npm audit` cannot accept an advisory, so one with no fixed version would block
// every PR. This one fails on each advisory of moderate severity or more, except those that
// npm-audit-allow.json lists with their reason, as deny.toml and .cargo/audit.toml do for Rust.
//
// Rules:
// - npm runs with `--include=dev --offline=false`: otherwise a user's npm config (`offline`,
//   `omit=dev`, NODE_ENV=production) makes it audit nothing and pass;
// - no report (npm does not start, the registry does not answer) is a failure;
// - an allowed advisory needs a reason, and leaves the list once npm no longer reports it.

import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

export const NPM_AUDIT = ['audit', '--json', '--include=dev', '--offline=false'];
export const ALLOW_FILE = 'scripts/ci/npm-audit-allow.json';
const BLOCKING = new Set(['moderate', 'high', 'critical']);

export class AuditError extends Error {}

// Runs a program and returns its exit status and output, as text.
export function run(program, args) {
  return spawnSync(program, args, { encoding: 'utf8' });
}

// The allow list: advisory id → why the repository accepts it for now.
export function readAllowed(path = new URL('npm-audit-allow.json', import.meta.url)) {
  return JSON.parse(readFileSync(path));
}

// The advisories of an `npm audit --json` report, each once.
export function advisories(report) {
  if (typeof report?.vulnerabilities !== 'object' || report.vulnerabilities === null) {
    throw new AuditError(`npm audit gave no report: ${report?.message ?? JSON.stringify(report)}`);
  }
  const found = new Map();
  for (const { via } of Object.values(report.vulnerabilities)) {
    // A name instead of an advisory: that package is only vulnerable through the named one.
    for (const advisory of via.filter((entry) => typeof entry === 'object')) {
      const id = advisory.url.split('/').at(-1);
      found.set(id, { id, severity: advisory.severity, name: advisory.name, title: advisory.title });
    }
  }
  return [...found.values()];
}

// What fails the audit: each blocking advisory outside the allow list, and each entry of the
// list without a reason or no longer reported.
export function problems(found, allowed) {
  const list = [];
  for (const advisory of found) {
    if (BLOCKING.has(advisory.severity) && !Object.hasOwn(allowed, advisory.id)) {
      list.push(`${advisory.id} (${advisory.severity}) in ${advisory.name}: ${advisory.title}`);
    }
  }
  for (const [id, reason] of Object.entries(allowed)) {
    if (typeof reason !== 'string' || reason.trim() === '') {
      list.push(`${id}: no reason in ${ALLOW_FILE}`);
    } else if (!found.some((advisory) => advisory.id === id)) {
      list.push(`${id}: in ${ALLOW_FILE}, but npm audit no longer reports it`);
    }
  }
  return list;
}

// The command line: prints the verdict and returns the exit code. An audit error prints its
// message alone; anything else is a bug of the script and prints its stack.
export function main({ runImpl = run, allowed, log = console.log, error = console.error } = {}) {
  try {
    const result = runImpl('npm', NPM_AUDIT);
    if (result.error) throw new AuditError(`could not run npm: ${result.error.message}`);
    let report;
    try {
      report = JSON.parse(result.stdout);
    } catch {
      throw new AuditError(`npm audit printed no report: ${result.stderr.trim()}`);
    }
    const found = advisories(report);
    const failures = problems(found, allowed ?? readAllowed());
    if (failures.length > 0) {
      throw new AuditError(`npm audit: ${failures.length} problem(s)\n${failures.join('\n')}`);
    }
    log(`npm audit: OK, ${found.length} advisory(ies), each below moderate or allowed`);
    return 0;
  } catch (failure) {
    error(failure instanceof AuditError ? failure.message : String(failure?.stack ?? failure));
    return 1;
  }
}

if (import.meta.main) {
  process.exitCode = main();
}
