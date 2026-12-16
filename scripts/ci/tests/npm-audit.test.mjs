// Guards scripts/ci/npm-audit.mjs: the audit fails on each npm advisory of moderate severity or
// more that the allow list does not give a reason for, and when npm gives no report.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

// Without npm on the PATH, a script that ran the audit when imported would fail at once and set
// the exit code (first test). The tests give `main` their own npm.
process.env.PATH = '';
const { main, readAllowed, run } = await import('../npm-audit.mjs');

const SCRIPT = fileURLToPath(new URL('../npm-audit.mjs', import.meta.url));
const ALLOW_FILE = 'scripts/ci/npm-audit-allow.json';
const GLOBPARTS = 'GHSA-g3hv-75wg-m249';
const ESCAPE = 'GHSA-c859-jr93-m5j4';

// An advisory as `npm audit --json` (npm 11) gives it, after the one it gave for minimatch 10.
function advisory(id, severity, title = 'minimatch has potential denial of service via globparts amplification') {
  return {
    source: 1244623,
    name: 'minimatch',
    dependency: 'minimatch',
    title,
    url: `https://github.com/advisories/${id}`,
    severity,
    cwe: ['CWE-405'],
    cvss: { score: 0, vectorString: null },
    range: '>=7.0.0 <11.0.1',
  };
}

// The report of `npm audit --json` for minimatch under Stryker: Stryker is vulnerable only
// through minimatch, which names it by its name.
function report(...found) {
  const vulnerabilities = {};
  if (found.length > 0) {
    vulnerabilities['@stryker-mutator/core'] = {
      name: '@stryker-mutator/core',
      severity: found[0].severity,
      isDirect: true,
      via: ['minimatch'],
      effects: [],
      range: '>=6.4.2',
      nodes: ['node_modules/@stryker-mutator/core'],
      fixAvailable: { name: '@stryker-mutator/core', version: '6.4.1', isSemVerMajor: true },
    };
    vulnerabilities.minimatch = {
      name: 'minimatch',
      severity: found[0].severity,
      isDirect: false,
      via: found,
      effects: ['@stryker-mutator/core'],
      range: '7.0.0 - 11.0.7',
      nodes: ['node_modules/minimatch'],
      fixAvailable: true,
    };
  }
  return JSON.stringify({
    auditReportVersion: 2,
    vulnerabilities,
    metadata: { vulnerabilities: { total: found.length }, dependencies: { total: 252 } },
  });
}

// Runs `main` against an npm that prints `stdout`, and returns what it did.
function audit(stdout, { dir, allowed = {}, stderr = '', error } = {}) {
  const calls = [];
  const out = [];
  const err = [];
  const code = main({
    dir,
    runImpl: (program, args) => {
      calls.push([program, args]);
      return { status: 1, stdout, stderr, error };
    },
    allowed,
    log: (line) => out.push(line),
    error: (line) => err.push(line),
  });
  return { code, calls, out, err };
}

test('importing the script runs no audit', () => {
  assert.equal(process.exitCode, undefined);
});

const ARGS = ['audit', '--json', '--include=dev', '--offline=false', '--registry=https://registry.npmjs.org/'];

test('the audit asks the public registry for a report of every dependency, dev ones too', () => {
  const { calls } = audit(report());
  assert.deepEqual(calls, [['npm', ARGS]]);
});

test('a report without advisories passes', () => {
  assert.deepEqual(audit(report()), {
    code: 0,
    calls: [['npm', ARGS]],
    out: ['npm audit: OK, 0 advisory(ies), each below moderate or allowed'],
    err: [],
  });
});

test('an advisory of moderate severity or more fails, named once', () => {
  for (const severity of ['moderate', 'high', 'critical']) {
    const { code, out, err } = audit(report(advisory(GLOBPARTS, severity)));
    assert.equal(code, 1, severity);
    assert.deepEqual(out, []);
    assert.deepEqual(err, [
      `npm audit: 1 problem(s)\n${GLOBPARTS} (${severity}) in minimatch: ` +
        'minimatch has potential denial of service via globparts amplification',
    ]);
  }
});

test('each advisory fails, even when several packages report it', () => {
  const globparts = advisory(GLOBPARTS, 'moderate');
  const escape = advisory(ESCAPE, 'moderate', 'minimatch.escape() output matches more or less');
  const twice = JSON.parse(report(globparts, escape));
  twice.vulnerabilities.glob = { ...twice.vulnerabilities.minimatch, name: 'glob', via: [globparts] };
  const { code, err } = audit(JSON.stringify(twice));
  assert.equal(code, 1);
  assert.deepEqual(err, [
    'npm audit: 2 problem(s)\n' +
      `${GLOBPARTS} (moderate) in minimatch: minimatch has potential denial of service via globparts amplification\n` +
      `${ESCAPE} (moderate) in minimatch: minimatch.escape() output matches more or less`,
  ]);
});

test('an advisory of a severity the script does not know fails', () => {
  for (const severity of ['medium', 'Moderate', undefined]) {
    const { code, err } = audit(report(advisory(GLOBPARTS, severity)));
    assert.equal(code, 1, severity);
    assert.deepEqual(err, [
      `npm audit: 1 problem(s)\n${GLOBPARTS} (${severity}) in minimatch: ` +
        'minimatch has potential denial of service via globparts amplification',
    ]);
  }
});

test('a report the script cannot read fails', () => {
  const other = JSON.parse(report(advisory(GLOBPARTS, 'moderate')));
  const cases = [
    [{ ...other, auditReportVersion: 3 }, 'npm audit gave a report of version 3, which this script cannot read'],
    [{ ...other, auditReportVersion: undefined }, 'npm audit gave a report of version undefined, which this script cannot read'],
    [{ ...other, vulnerabilities: [] }, 'npm audit gave no report: {"auditReportVersion":2,"vulnerabilities":[],"metadata":{"vulnerabilities":{"total":1},"dependencies":{"total":252}}}'],
    // An advisory given by its id alone, not as a package of the report.
    [
      { ...other, vulnerabilities: { minimatch: { ...other.vulnerabilities.minimatch, via: [GLOBPARTS] } } },
      `npm audit says minimatch is vulnerable through ${GLOBPARTS}, which its report does not list`,
    ],
    // Even behind an allowed advisory, reached through minimatch.
    [
      { ...other, vulnerabilities: { ...other.vulnerabilities, foo: { name: 'foo', severity: 'critical', via: ['minimatch', 'GHSA-aaaa-bbbb-cccc'] } } },
      'npm audit says foo is vulnerable through GHSA-aaaa-bbbb-cccc, which its report does not list',
      { [GLOBPARTS]: 'allowed for this test' },
    ],
    [
      { ...other, vulnerabilities: { ...other.vulnerabilities, minimatch: { ...other.vulnerabilities.minimatch, via: [advisory(ESCAPE, 'low')] } } },
      'npm audit rates @stryker-mutator/core moderate, but it reaches no advisory of moderate severity or more',
    ],
    // An allowed advisory of minimatch does not stand for another package's.
    [
      { ...other, vulnerabilities: { ...other.vulnerabilities, foo: { name: 'foo', severity: 'critical', via: [advisory(ESCAPE, 'low')] } } },
      'npm audit rates foo critical, but it reaches no advisory of moderate severity or more',
      { [GLOBPARTS]: 'allowed for this test' },
    ],
    // Two packages that only name each other.
    [
      { ...other, vulnerabilities: { a: { name: 'a', severity: 'high', via: ['b'] }, b: { name: 'b', severity: 'high', via: ['a'] } } },
      'npm audit rates a high, but it reaches no advisory of moderate severity or more',
    ],
  ];
  for (const [printed, message, allowed] of cases) {
    const { code, err } = audit(JSON.stringify(printed), { allowed });
    assert.equal(code, 1, message);
    assert.deepEqual(err, [message]);
  }
});

test('an advisory below moderate passes', () => {
  for (const severity of ['info', 'low']) {
    assert.deepEqual(audit(report(advisory(GLOBPARTS, severity))).out, [
      'npm audit: OK, 1 advisory(ies), each below moderate or allowed',
    ]);
  }
});

test('an advisory passes when the allow list gives its reason', () => {
  const allowed = { [GLOBPARTS]: 'no fixed version yet; only Stryker uses it, on our own files' };
  const { code, out, err } = audit(report(advisory(GLOBPARTS, 'high'), advisory(ESCAPE, 'low')), { allowed });
  assert.equal(code, 0);
  assert.deepEqual(out, ['npm audit: OK, 2 advisory(ies), each below moderate or allowed']);
  assert.deepEqual(err, []);
});

test('an allowed advisory without a reason fails', () => {
  for (const reason of ['', '  ', null, 3]) {
    const { code, err } = audit(report(advisory(GLOBPARTS, 'moderate')), { allowed: { [GLOBPARTS]: reason } });
    assert.equal(code, 1, JSON.stringify(reason));
    assert.deepEqual(err, [`npm audit: 1 problem(s)\n${GLOBPARTS}: no reason in ${ALLOW_FILE}`]);
  }
});

test('an allowed advisory that npm no longer reports fails', () => {
  const { code, err } = audit(report(advisory(ESCAPE, 'low')), { allowed: { [GLOBPARTS]: 'fixed since' } });
  assert.equal(code, 1);
  assert.deepEqual(err, [`npm audit: 1 problem(s)\n${GLOBPARTS}: in ${ALLOW_FILE}, but npm audit no longer reports it`]);
});

test('the audit fails when npm gives no report', () => {
  const refused =
    'request to http://127.0.0.1:9/-/npm/v1/security/advisories/bulk failed, reason: connect ECONNREFUSED 127.0.0.1:9';
  const cases = [
    // What npm 11 prints when the registry does not answer.
    [JSON.stringify({ message: refused, error: { summary: '', detail: '' } }), `npm audit gave no report: ${refused}`],
    ['null', 'npm audit gave no report: null'],
    ['{"vulnerabilities":null}', 'npm audit gave no report: {"vulnerabilities":null}'],
    ['', 'npm audit printed no report: npm error audit endpoint returned an error'],
  ];
  for (const [stdout, message] of cases) {
    const { code, out, err } = audit(stdout, { stderr: 'npm error audit endpoint returned an error\n' });
    assert.equal(code, 1, stdout);
    assert.deepEqual([out, err], [[], [message]]);
  }
  const { code, err } = audit(null, { error: new Error('spawnSync npm ENOENT') });
  assert.equal(code, 1);
  assert.deepEqual(err, ['could not run npm: spawnSync npm ENOENT']);
});

test('a bug of the script fails with its stack', () => {
  for (const [thrown, printed] of [
    [new TypeError('boom'), /^TypeError: boom\n {4}at /],
    [undefined, /^undefined$/],
  ]) {
    const err = [];
    const code = main({
      runImpl: () => {
        throw thrown;
      },
      allowed: {},
      log: () => {},
      error: (line) => err.push(line),
    });
    assert.equal(code, 1);
    assert.match(err[0], printed);
  }
});

test('the audit of a lane reads its lockfile and its own allow list', () => {
  const allowed = { [GLOBPARTS]: 'no fixed version yet' };
  const passed = audit(report(advisory(GLOBPARTS, 'high')), { dir: 'design', allowed });
  assert.deepEqual(passed, {
    code: 0,
    calls: [['npm', [...ARGS, '--prefix', 'design']]],
    out: ['npm audit: OK, 1 advisory(ies), each below moderate or allowed'],
    err: [],
  });
  const file = 'scripts/ci/npm-audit-allow-design.json';
  const unreasoned = audit(report(advisory(GLOBPARTS, 'high')), { dir: 'design', allowed: { [GLOBPARTS]: '' } });
  assert.deepEqual(unreasoned.err, [`npm audit: 1 problem(s)\n${GLOBPARTS}: no reason in ${file}`]);
  const gone = audit(report(), { dir: 'design', allowed });
  assert.deepEqual(gone.err, [`npm audit: 1 problem(s)\n${GLOBPARTS}: in ${file}, but npm audit no longer reports it`]);
});

test('a lane is named by its directory at the root, and nothing else runs npm', () => {
  for (const dir of ['.', '../design', 'design/', 'Design', '1design', '--prefix=/', 'design web']) {
    const { code, calls, out, err } = audit(report(), { dir });
    assert.deepEqual({ code, calls, out }, { code: 1, calls: [], out: [] }, dir);
    assert.deepEqual(err, [`npm audit takes a directory of the root by its name, not ${JSON.stringify(dir)}`], dir);
  }
  assert.deepEqual(audit(report(), { dir: 'design-2' }).calls, [['npm', [...ARGS, '--prefix', 'design-2']]]);
});

test('the allow list of a lane is its own file, read when the audit is not given one', () => {
  const calls = [];
  const out = [];
  const code = main({
    dir: 'design',
    runImpl: (program, args) => {
      calls.push([program, args]);
      return { status: 0, stdout: report(), stderr: '' };
    },
    log: (line) => out.push(line),
    error: (line) => out.push(line),
  });
  assert.deepEqual({ code, calls, out }, {
    code: 0,
    calls: [['npm', [...ARGS, '--prefix', 'design']]],
    out: ['npm audit: OK, 0 advisory(ies), each below moderate or allowed'],
  });
  assert.deepEqual(readAllowed(new URL('../npm-audit-allow-design.json', import.meta.url)), {});
  // A lane without its own allow list fails: it never falls back on that of the root.
  const err = [];
  const missing = main({
    dir: 'nolane',
    runImpl: () => ({ status: 0, stdout: report(), stderr: '' }),
    log: () => {},
    error: (line) => err.push(line),
  });
  assert.equal(missing, 1);
  assert.match(err[0], /^Error: ENOENT: .*scripts\/ci\/npm-audit-allow-nolane\.json'/);
});

test('run starts a program and returns its output as text', () => {
  const result = run(process.execPath, ['-e', 'process.stdout.write("ok"); process.exit(3)']);
  assert.equal(result.status, 3);
  assert.equal(result.stdout, 'ok');
});

test('the allow list of the repository reads, with a reason for each advisory', () => {
  const allowed = readAllowed();
  assert.equal(Object.getPrototypeOf(allowed), Object.prototype);
  for (const [id, reason] of Object.entries(allowed)) {
    assert.match(id, /^GHSA(-[0-9a-z]{4}){3}$/);
    assert.ok(typeof reason === 'string' && reason.trim() !== '', id);
  }
  const path = join(mkdtempSync(join(tmpdir(), 'npm-audit-')), 'allow.json');
  writeFileSync(path, JSON.stringify({ [GLOBPARTS]: 'a reason' }));
  assert.deepEqual(readAllowed(path), { [GLOBPARTS]: 'a reason' });
});

test('the command line prints the failure and exits with 1', () => {
  // Keeps the rest of the environment (the mutation tool passes the active mutant through it).
  const result = spawnSync(process.execPath, [SCRIPT], { env: { ...process.env, PATH: '' }, encoding: 'utf8' });
  assert.equal(result.status, 1);
  assert.equal(result.stdout, '');
  assert.equal(result.stderr, 'could not run npm: spawnSync npm ENOENT\n');
  const lane = spawnSync(process.execPath, [SCRIPT, '../design'], { env: { ...process.env, PATH: '' }, encoding: 'utf8' });
  assert.equal(lane.status, 1);
  assert.equal(lane.stderr, 'npm audit takes a directory of the root by its name, not "../design"\n');
});
