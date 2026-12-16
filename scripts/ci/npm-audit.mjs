#!/usr/bin/env node
// Audit of the npm dependencies of the repository, run by the repo checks and by
// `cargo xtask verify`. With the name of a directory at the root (`design`), it audits the
// lockfile of that lane instead, against its own allow list, npm-audit-allow-<name>.json.
//
// Why a script: `npm audit` cannot accept an advisory, so one with no fixed version would block
// every PR. This one fails on each advisory of moderate severity or more, except those that
// npm-audit-allow.json lists with their reason, as deny.toml and .cargo/audit.toml do for Rust.
//
// Rules:
// - npm runs with `--include=dev --offline=false` and the public registry: otherwise a user's
//   npm config (`offline`, `omit=dev`, NODE_ENV=production, a mirror without advisories) makes
//   it audit nothing and pass;
// - no report (npm does not start, the registry does not answer) is a failure, and so is a
//   report this script does not know how to read: only `info` and `low` pass;
// - an allowed advisory needs a reason, and leaves the list once npm no longer reports it.

import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

export const NPM_AUDIT = ['audit', '--json', '--include=dev', '--offline=false', '--registry=https://registry.npmjs.org/'];
export const ALLOW_FILE = 'scripts/ci/npm-audit-allow.json';
const LANE = /^[a-z][a-z0-9-]*$/;
const PASSING = new Set(['info', 'low']);
const blocking = (severity) => !PASSING.has(severity);

export class AuditError extends Error {}

// Runs a program and returns its exit status and output, as text.
export function run(program, args) {
  return spawnSync(program, args, { encoding: 'utf8' });
}

// The allow list: advisory id → why the repository accepts it for now.
export function readAllowed(path = new URL('npm-audit-allow.json', import.meta.url)) {
  return JSON.parse(readFileSync(path));
}

// The advisories of an `npm audit --json` report (version 2, npm 7 and later), each once.
export function advisories(report) {
  const packages = report?.vulnerabilities;
  if (typeof packages !== 'object' || packages === null || Array.isArray(packages)) {
    throw new AuditError(`npm audit gave no report: ${report?.message ?? JSON.stringify(report)}`);
  }
  if (report.auditReportVersion !== 2) {
    throw new AuditError(`npm audit gave a report of version ${report.auditReportVersion}, which this script cannot read`);
  }
  const found = new Map();
  for (const { via } of Object.values(report.vulnerabilities)) {
    // A name instead of an advisory: that package is only vulnerable through the named one.
    for (const advisory of via.filter((entry) => typeof entry === 'object')) {
      const id = advisory.url.split('/').at(-1);
      found.set(id, { id, severity: advisory.severity, name: advisory.name, title: advisory.title });
    }
  }
  // A name in `via` is a package of the report: otherwise the report is misread, and an
  // advisory given by its id alone could hide behind another, allowed one.
  for (const [name, { via }] of Object.entries(packages)) {
    const unknown = via.find((entry) => typeof entry === 'string' && !Object.hasOwn(packages, entry));
    if (unknown !== undefined) {
      throw new AuditError(`npm audit says ${name} is vulnerable through ${unknown}, which its report does not list`);
    }
  }
  // Each package rated moderate or more reaches an advisory of that level, itself or through the
  // packages it names: otherwise the report is misread.
  const reaches = (name, seen) => {
    if (seen.has(name)) return false;
    seen.add(name);
    return packages[name].via.some((entry) =>
      typeof entry === 'object' ? blocking(entry.severity) : reaches(entry, seen),
    );
  };
  for (const [name, { severity }] of Object.entries(packages)) {
    if (blocking(severity) && !reaches(name, new Set())) {
      throw new AuditError(`npm audit rates ${name} ${severity}, but it reaches no advisory of moderate severity or more`);
    }
  }
  return [...found.values()];
}

// What fails the audit: each blocking advisory outside the allow list, and each entry of the
// list without a reason or no longer reported.
export function problems(found, allowed, file) {
  const list = [];
  for (const advisory of found) {
    if (blocking(advisory.severity) && !Object.hasOwn(allowed, advisory.id)) {
      list.push(`${advisory.id} (${advisory.severity}) in ${advisory.name}: ${advisory.title}`);
    }
  }
  for (const [id, reason] of Object.entries(allowed)) {
    if (typeof reason !== 'string' || reason.trim() === '') {
      list.push(`${id}: no reason in ${file}`);
    } else if (!found.some((advisory) => advisory.id === id)) {
      list.push(`${id}: in ${file}, but npm audit no longer reports it`);
    }
  }
  return list;
}

// The command line: prints the verdict and returns the exit code. An audit error prints its
// message alone; anything else is a bug of the script and prints its stack. `dir` names the
// directory of a lane at the root; without it, the audit is that of the root.
export function main({ dir = '', runImpl = run, allowed, log = console.log, error = console.error } = {}) {
  try {
    if (dir !== '' && !LANE.test(dir)) {
      throw new AuditError(`npm audit takes a directory of the root by its name, not ${JSON.stringify(dir)}`);
    }
    const lane = dir === '' ? [] : ['--prefix', dir];
    const file = dir === '' ? ALLOW_FILE : `scripts/ci/npm-audit-allow-${dir}.json`;
    const result = runImpl('npm', [...NPM_AUDIT, ...lane]);
    if (result.error) throw new AuditError(`could not run npm: ${result.error.message}`);
    let report;
    try {
      report = JSON.parse(result.stdout);
    } catch {
      throw new AuditError(`npm audit printed no report: ${result.stderr.trim()}`);
    }
    const found = advisories(report);
    const failures = problems(found, allowed ?? readAllowed(new URL(`../../${file}`, import.meta.url)), file);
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
  process.exitCode = main({ dir: process.argv[2] });
}
