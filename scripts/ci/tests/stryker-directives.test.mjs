// Guards scripts/ci/stryker-directives.mjs, and the repository with it: a mutant that Stryker
// ignores must say which mutator and why, on the line above the code, and nothing else may make
// Stryker ignore mutants (its configs, the scripts that run it, a Babel config), so that kill or
// justify cannot turn into a silent `disable all`.
import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { devNull, tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

// git here reads no config of the machine and no variable of a calling git (a hook sets GIT_DIR).
for (const name of Object.keys(process.env)) {
  if (name.startsWith('GIT_')) delete process.env[name];
}
process.env.GIT_CONFIG_GLOBAL = devNull;
process.env.GIT_CONFIG_NOSYSTEM = '1';

const { MUTATORS, configRefusals, directiveRefusals, packageRefusals, repositoryRefusals } = await import(
  '../stryker-directives.mjs'
);

const ROOT = fileURLToPath(new URL('../../..', import.meta.url));
const WHY = 'a Stryker directive must be `// Stryker disable next-line <Mutator>: <reason>`, alone on its line';
const MARKUP = 'a markup file holds no Stryker directive: Stryker reads those of its <script> blocks';
const refusals = (text, path = 'a.mjs') => directiveRefusals(path, text);
const refused = (line, path = 'a.mjs') => [`${path}:${line}: ${WHY}`];

test('the mutators a directive may name are those of the Stryker of the lockfile', async () => {
  const mutate = join(ROOT, 'node_modules/@stryker-mutator/instrumenter/dist/src/mutators/mutate.js');
  const { allMutators } = await import(pathToFileURL(mutate));
  assert.deepEqual([...MUTATORS].sort(), allMutators.map((mutator) => mutator.name).sort());
});

test('the guard reads comments with the @babel/parser that Stryker parses with', () => {
  const lock = JSON.parse(readFileSync(join(ROOT, 'package-lock.json'), 'utf8')).packages;
  const manifest = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf8'));
  // The instrumenter parses with the @babel/core of the root, which reads the @babel/parser of the
  // root, the one the guard imports: none of them has a copy of its own.
  assert.equal(lock['node_modules/@stryker-mutator/instrumenter/node_modules/@babel/core'], undefined);
  assert.equal(lock['node_modules/@babel/core/node_modules/@babel/parser'], undefined);
  assert.equal(lock['node_modules/@stryker-mutator/instrumenter/node_modules/@babel/parser'], undefined);
  assert.equal(manifest.devDependencies['@babel/parser'], lock['node_modules/@babel/parser'].version);
});

test('a directive of one mutator, or of several, with a reason, alone on its line, passes', () => {
  assert.deepEqual(refusals('// Stryker disable next-line StringLiteral: equivalent, both decode UTF-8\nf();\n'), []);
  assert.deepEqual(refusals('if (a) {\n  // Stryker disable next-line EqualityOperator,Regex: equivalent, see above\n  f();\n}\n'), []);
  assert.deepEqual(refusals('// Stryker disable next-line Regex: a\r\nf();\r\n'), []);
});

test('a directive that disables every mutator, in any case, is refused', () => {
  assert.deepEqual(refusals('f();\n// Stryker disable all\ng();\n'), refused(2));
  for (const name of ['all', 'All', 'ALL', 'StringLiteral,All']) {
    const line = `// Stryker disable next-line ${name}: equivalent, see above`;
    assert.deepEqual(refusals(`${line}\n`), refused(1), line);
  }
});

test('a directive that names a mutator Stryker does not have is refused', () => {
  for (const name of ['Stringliteral', 'StringLiterals', 'Regex,Strin', 'Unknown']) {
    const line = `// Stryker disable next-line ${name}: equivalent, see above`;
    assert.deepEqual(refusals(`${line}\n`), refused(1), line);
  }
});

test('a directive without next-line, which disables until the end of the file, is refused', () => {
  assert.deepEqual(refusals('// Stryker disable StringLiteral: equivalent, see above\n'), refused(1));
  assert.deepEqual(refusals('// Stryker restore all\n'), refused(1));
});

test('a directive without a reason, or with a reason of no letter, is refused', () => {
  for (const line of [
    '// Stryker disable next-line StringLiteral',
    '// Stryker disable next-line StringLiteral:',
    '// Stryker disable next-line StringLiteral: ',
    '// Stryker disable next-line StringLiteral: ...',
    '// Stryker disable next-line StringLiteral:equivalent',
    '// Stryker disable next-line StringLiteral:  equivalent',
    '// Stryker disable next-line StringLiteral, Regex: equivalent',
  ]) {
    assert.deepEqual(refusals(`${line}\n`), refused(1), line);
  }
});

test('a directive in a block comment, even over several lines, is refused', () => {
  assert.deepEqual(refusals('/* Stryker disable next-line StringLiteral: equivalent, see above */\n'), refused(1));
  assert.deepEqual(refusals('f();\n/*\n Stryker disable all\n*/\n'), refused(2));
});

test('a directive after code on its line, even after a string that holds //, is refused', () => {
  assert.deepEqual(refusals('f(); // Stryker disable next-line StringLiteral: equivalent, see above\n'), refused(1));
  assert.deepEqual(refusals("const u = 'http://example.org'; // Stryker disable all\n"), refused(1));
});

test('a directive in another case or spacing, which Stryker may read, is refused', () => {
  for (const line of [
    '// stryker disable all',
    '//  Stryker disable next-line StringLiteral: equivalent, see above',
    '//Stryker  disable next-line StringLiteral: equivalent, see above',
    '// STRYKER RESTORE all',
  ]) {
    assert.deepEqual(refusals(`${line}\n`), refused(1), line);
  }
});

test('each refused directive is reported with its line, once', () => {
  assert.deepEqual(refusals('a();\n// Stryker disable all\nb();\n\n// Stryker restore all\n'), [...refused(2), ...refused(5)]);
});

test('a string, a comment that only names Stryker, or one that quotes the form, is no directive', () => {
  assert.deepEqual(refusals('// A justified mutant carries a `// Stryker disable next-line <Mutator>: <reason>`.\n'), []);
  assert.deepEqual(refusals('// See the Stryker docs: disable comments are explained there.\n'), []);
  assert.deepEqual(refusals('// Stryker disablement is not a directive.\n'), []);
  assert.deepEqual(refusals("const s = '// Stryker disable all';\n"), []);
  assert.deepEqual(refusals('/** Stryker disable all is refused by the guard. */\n'), []);
});

test('each extension is read with the syntax Stryker reads it with, in any case', () => {
  for (const path of ['a.ts', 'a.mts', 'a.cts', 'A.TS']) {
    assert.deepEqual(refusals('const y = <number>x;\n// Stryker disable all\n', path), refused(2, path), path);
    assert.deepEqual(refusals('@dec class A { @m() f() {} }\n// Stryker disable all\n', path), refused(2, path), path);
  }
  for (const path of ['a.js', 'a.mjs', 'a.cjs', 'a.jsx', 'A.MJS']) {
    assert.deepEqual(refusals('const e = <a />;\n// Stryker disable all\n', path), refused(2, path), path);
    assert.deepEqual(refusals("@dec class A {}\nexport v from 'mod';\n// Stryker disable all\n", path), refused(3, path), path);
  }
  assert.deepEqual(refusals('const e: unknown = <a />;\n// Stryker disable all\n', 'a.tsx'), refused(2, 'a.tsx'));
  // The proposals Stryker reads in JavaScript, and import.meta, which Babel 8 reads by itself.
  const proposals = [
    'let a = do { 1 };',
    'a::b;',
    'function* g() { function.sent; }',
    'x |> f;',
    'function h(c = throw new Error()) {}',
    '%DebugPrint(x);',
    'f(?, 1);',
    'import.meta.url;',
  ];
  assert.deepEqual(refusals(`${proposals.join('\n')}\n// Stryker disable all\n`), refused(9));
  // A module, as Stryker parses every file.
  assert.deepEqual(refusals("import a from 'a';\nexport const e = <a />;\n// Stryker disable all\n"), refused(3));
});

test('a file that Babel cannot parse is refused, since its comments go unchecked', () => {
  const [refusal, ...rest] = refusals('const = 1;\n');
  assert.deepEqual(rest, []);
  assert.match(refusal, /^a\.mjs: Babel cannot parse it: \S/);
});

test('a markup file that Stryker parses holds no Stryker directive at all', () => {
  for (const path of ['a.html', 'a.htm', 'a.vue', 'a.svelte', 'A.HTML']) {
    assert.deepEqual(refusals('<p>Schuss</p>\n<script>\n// Stryker disable all\n</script>\n', path), [`${path}:3: ${MARKUP}`], path);
  }
  assert.deepEqual(refusals('<script>// stryker  restore all</script>\n', 'a.html'), [`a.html:1: ${MARKUP}`]);
  assert.deepEqual(refusals('<p>Stryker mutates the scripts.</p>\n<script>f();</script>\n', 'a.html'), []);
});

test('a Stryker config may only choose its files, runner, reports and paths', () => {
  const config = {
    $schema: './node_modules/@stryker-mutator/core/schema/stryker-schema.json',
    mutate: ['*.mjs', '!stryker.config.mjs'],
    testRunner: 'vitest',
    plugins: ['@stryker-mutator/vitest-runner'],
    commandRunner: { command: 'npm test' },
    vitest: { configFile: 'vite.config.ts' },
    checkers: ['typescript'],
    tsconfigFile: 'tsconfig.json',
    coverageAnalysis: 'off',
    reporters: ['clear-text'],
    jsonReporter: { fileName: 'report.json' },
    htmlReporter: { fileName: 'report.html' },
    concurrency: 2,
    timeoutMS: 10_000,
    timeoutFactor: 2,
    thresholds: { high: 100, low: 100, break: 100 },
    inPlace: true,
    tempDirName: '.stryker-tmp',
  };
  assert.deepEqual(configRefusals('s.mjs', config), []);
  assert.deepEqual(configRefusals('s.mjs', { ...config, mutator: { excludedMutations: ['StringLiteral'] } }), [
    's.mjs: the Stryker option mutator is not allowed: only those that cannot hide mutants are',
  ]);
  assert.deepEqual(configRefusals('s.mjs', { ...config, ignorers: ['x'], dryRunOnly: true, ignoreStatic: true }), [
    's.mjs: the Stryker option ignorers is not allowed: only those that cannot hide mutants are',
    's.mjs: the Stryker option dryRunOnly is not allowed: only those that cannot hide mutants are',
    's.mjs: the Stryker option ignoreStatic is not allowed: only those that cannot hide mutants are',
  ]);
});

test('a Stryker config breaks below a score of 100, loads only the runners of Stryker, excludes only itself', () => {
  const base = { thresholds: { high: 100, low: 100, break: 100 } };
  assert.deepEqual(configRefusals('s.mjs', {}), ['s.mjs: thresholds.break must be 100']);
  assert.deepEqual(configRefusals('s.mjs', { thresholds: { break: 99 } }), ['s.mjs: thresholds.break must be 100']);
  assert.deepEqual(configRefusals('s.mjs', { ...base, plugins: ['./ignore-all.mjs', '@stryker-mutator/vitest-runner'] }), [
    's.mjs: the Stryker plugin ./ignore-all.mjs is not a runner or checker of Stryker',
  ]);
  assert.deepEqual(configRefusals('s.mjs', { ...base, plugins: ['@stryker-mutator/typescript-checker', '@stryker-mutator/jest-runner'] }), []);
  assert.deepEqual(configRefusals('s.mjs', { ...base, plugins: ['@stryker-mutator/vitest-runnerx', 'x@stryker-mutator/vitest-runner'] }), [
    's.mjs: the Stryker plugin @stryker-mutator/vitest-runnerx is not a runner or checker of Stryker',
    's.mjs: the Stryker plugin x@stryker-mutator/vitest-runner is not a runner or checker of Stryker',
  ]);
  assert.deepEqual(configRefusals('s.mjs', { ...base, mutate: ['*.mjs', '!gate.mjs', '!lib/stryker.config.mjs', '!stryker.config.mjsx'] }), [
    's.mjs: mutate may exclude its own config only, not !gate.mjs',
    's.mjs: mutate may exclude its own config only, not !stryker.config.mjsx',
  ]);
});

test('a Stryker config may leave out of its sandbox only plain paths outside what it mutates', () => {
  const base = { thresholds: { high: 100, low: 100, break: 100 }, mutate: ['scripts/ci/*.mjs', '!scripts/ci/stryker.config.mjs'] };
  const kept = ['/target', '/ios/SchussKit/.build', '/web/test-results', '/a-b_c.d/Schuss2', '/scripts.mjs', '/...'];
  assert.deepEqual(configRefusals('s.mjs', { ...base, ignorePatterns: kept }), []);
  assert.deepEqual(configRefusals('s.mjs', { ...base, mutate: ['target.mjs', 'gate-x/a.mjs', 'b_c/*.mjs'], ignorePatterns: ['/target'] }), []);
  const glob = (pattern) => `s.mjs: ignorePatterns may name only a path from the directory of the config, without a glob, not ${pattern}`;
  const paths = ['target', 'a/b', '/a*', '/a/?', '/{a,b}', '/[ab]', '!/a', '/a/./b', '/a/../b', '/..', '/a/.', '/a//b', '/a/', '/', '/a b', ''];
  assert.deepEqual(configRefusals('s.mjs', { ...base, ignorePatterns: paths }), paths.map(glob));
  const hides = (pattern) => `s.mjs: ignorePatterns may not reach into the directories that mutate names, as ${pattern} does`;
  assert.deepEqual(configRefusals('s.mjs', { ...base, ignorePatterns: ['/scripts', '/scripts/ci', '/scripts/ci/gate.mjs', '/target'] }), [
    hides('/scripts'),
    hides('/scripts/ci'),
    hides('/scripts/ci/gate.mjs'),
  ]);
  for (const mutate of [['*.mjs'], ['gate*.mjs'], ['gate.mjs:1-5'], ['./scripts/ci/*.mjs'], ['../x/*.mjs'], ['.github/x.mjs'], ['{a,b}/x.mjs'], ['scripts/ci/*.mjs', 'x/**/*.mjs', '**/*.mjs']]) {
    assert.deepEqual(configRefusals('s.mjs', { ...base, mutate, ignorePatterns: ['/target'] }), [hides('/target')], mutate.join(' '));
  }
  assert.deepEqual(configRefusals('s.mjs', { ...base, mutate: ['scripts/ci/*.mjs', 'target/x.mjs'], ignorePatterns: ['/target'] }), [hides('/target')]);
  assert.deepEqual(configRefusals('s.mjs', { ...base, mutate: ['gate.mjs'], ignorePatterns: ['/gate.mjs', '/gate'] }), [hides('/gate.mjs')]);
  const { mutate, ...unbounded } = base;
  assert.deepEqual(configRefusals('s.mjs', { ...unbounded, ignorePatterns: ['/target'] }), [hides('/target')]);
  assert.deepEqual(configRefusals('s.mjs', { ...base, mutate: ['!scripts/ci/stryker.config.mjs'], ignorePatterns: ['/target'] }), [hides('/target')]);
  assert.deepEqual(configRefusals('s.mjs', { ...base, ignorePatterns: [] }), []);
  assert.deepEqual(configRefusals('s.mjs', unbounded), []);
});

test('a script runs Stryker as stryker run, and no package.json configures Babel', () => {
  assert.deepEqual(packageRefusals('package.json', { scripts: { 'test:mutation': 'stryker run', test: 'node --test' } }), []);
  assert.deepEqual(
    packageRefusals('web/package.json', {
      scripts: { a: 'stryker run --dryRunOnly', b: 'npx stryker run', c: 'stryker run && echo', d: 'node x.mjs' },
      babel: { plugins: [] },
    }),
    [
      'web/package.json: the script a runs Stryker otherwise than `stryker run`',
      'web/package.json: the script b runs Stryker otherwise than `stryker run`',
      'web/package.json: the script c runs Stryker otherwise than `stryker run`',
      'web/package.json: a babel key changes what Stryker parses',
    ],
  );
  assert.deepEqual(packageRefusals('package.json', {}), []);
});

test('a lane may mutate its diff by a script of its own, next to a full `stryker run`, and nothing more', () => {
  // The design lane, as the web lane: its script gives Stryker the changed lines, and the lane
  // tests that script itself. The full mutation of the night stays `stryker run`.
  const design = { 'test:mutation': 'node mutate-diff.mjs', 'test:mutation:full': 'stryker run' };
  assert.deepEqual(packageRefusals('design/package.json', { scripts: design }), []);
  assert.deepEqual(packageRefusals('web/package.json', { scripts: { 'test:mutation': 'node scripts/mutate-diff.mjs' } }), []);
  // A script that names Stryker is still `stryker run`, whatever the script next to it does.
  assert.deepEqual(
    packageRefusals('design/package.json', {
      scripts: {
        ...design,
        'test:mutation:full': 'stryker run --mutate color.mjs',
        both: 'node mutate-diff.mjs && stryker run',
        quiet: 'node mutate-diff.mjs; stryker run --dryRunOnly',
      },
    }),
    [
      'design/package.json: the script test:mutation:full runs Stryker otherwise than `stryker run`',
      'design/package.json: the script both runs Stryker otherwise than `stryker run`',
      'design/package.json: the script quiet runs Stryker otherwise than `stryker run`',
    ],
  );
});

// A repository with one commit of `files` (path → text), then `untracked` written after it.
function repository(files, untracked = {}) {
  const root = mkdtempSync(join(tmpdir(), 'directives-'));
  const write = (entries) => {
    for (const [path, text] of Object.entries(entries)) {
      mkdirSync(dirname(join(root, path)), { recursive: true });
      writeFileSync(join(root, path), text);
    }
  };
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' });
  git('init', '-q', '-b', 'main');
  git('config', 'user.email', 'test@example.com');
  git('config', 'user.name', 'test');
  write(files);
  git('add', '-A');
  git('commit', '-q', '-m', 'test: files');
  write(untracked);
  return root;
}

test('the repository check reads every script and source file, committed or not', async (t) => {
  const bad = '// Stryker disable all\n';
  const root = repository(
    {
      'a.js': bad,
      'b.mjs': bad,
      'c.cjs': bad,
      'web/src/d.ts': bad,
      'web/src/e.tsx': bad,
      'f.mts': bad,
      'g.cts': bad,
      'h.jsx': bad,
      'i.html': `<script>\n${bad}</script>\n`,
      'notes.md': bad,
      'data.json': bad,
      'mjs': bad,
      '.gitignore': 'ignored/\n',
    },
    { 'new.mjs': bad, 'ignored/x.mjs': bad },
  );
  t.after(() => rmSync(root, { recursive: true, force: true }));
  assert.deepEqual((await repositoryRefusals(root)).sort(), [
    ...['a.js', 'b.mjs', 'c.cjs', 'f.mts', 'g.cts', 'h.jsx'].map((path) => `${path}:1: ${WHY}`),
    `i.html:2: ${MARKUP}`,
    `new.mjs:1: ${WHY}`,
    ...['web/src/d.ts', 'web/src/e.tsx'].map((path) => `${path}:1: ${WHY}`),
  ]);
});

test('the repository check reads every Stryker config, package.json and Babel config', async (t) => {
  const root = repository({
    'stryker.config.mjs': 'export default { thresholds: { break: 100 } };\n',
    'design/stryker.config.mjs': "export default { thresholds: { break: 100 }, mutator: { excludedMutations: ['Regex'] } };\n",
    'web/stryker.conf.json': '{ "thresholds": { "break": 90 } }\n',
    'web/.stryker.conf.cjs': 'module.exports = { thresholds: { break: 100 }, dryRunOnly: true };\n',
    'package.json': '{ "scripts": { "test:mutation": "stryker run" } }\n',
    'design/package.json': '{ "scripts": { "test:mutation": "stryker run --dryRunOnly" } }\n',
    'web/babel.config.json': '{}\n',
    'web/.babelrc': '{}\n',
    'web/.babelrc.mjs': 'export default {};\n',
    'web/babel.config.cts': 'export = {};\n',
    'web/babelconfig.json': '{}\n',
    'web/notbabel.config.json': '{}\n',
    'web/babel.config.json.bak': '{}\n',
    'web/xstryker.config.mjs': 'export default { dryRunOnly: true };\n',
    'tools/babel.config.js': 'module.exports = {};\n',
    'tools/.babelrc.js': 'module.exports = {};\n',
    'tools/stryker.config.js': 'module.exports = { thresholds: { break: 100 }, ignoreStatic: true };\n',
  });
  t.after(() => rmSync(root, { recursive: true, force: true }));
  assert.deepEqual((await repositoryRefusals(root)).sort(), [
    'design/package.json: the script test:mutation runs Stryker otherwise than `stryker run`',
    'design/stryker.config.mjs: the Stryker option mutator is not allowed: only those that cannot hide mutants are',
    'tools/.babelrc.js: a Babel config changes what Stryker parses',
    'tools/babel.config.js: a Babel config changes what Stryker parses',
    'tools/stryker.config.js: the Stryker option ignoreStatic is not allowed: only those that cannot hide mutants are',
    'web/.babelrc.mjs: a Babel config changes what Stryker parses',
    'web/.babelrc: a Babel config changes what Stryker parses',
    'web/.stryker.conf.cjs: the Stryker option dryRunOnly is not allowed: only those that cannot hide mutants are',
    'web/babel.config.cts: a Babel config changes what Stryker parses',
    'web/babel.config.json: a Babel config changes what Stryker parses',
    'web/stryker.conf.json: thresholds.break must be 100',
  ]);
});

test('the repository check passes files with no directive, and skips a deleted file', async (t) => {
  const root = repository({ 'a.mjs': 'f();\n', 'gone.mjs': '// Stryker disable all\n' });
  t.after(() => rmSync(root, { recursive: true, force: true }));
  rmSync(join(root, 'gone.mjs'));
  assert.deepEqual(await repositoryRefusals(root), []);
});

test('the repository check fails when git cannot list the files', async (t) => {
  const root = mkdtempSync(join(tmpdir(), 'directives-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  process.env.GIT_CEILING_DIRECTORIES = dirname(root);
  t.after(() => delete process.env.GIT_CEILING_DIRECTORIES);
  await assert.rejects(repositoryRefusals(root), { message: /^git ls-files failed: \S[^\n]*$/ });
});

test('nothing in this repository makes Stryker ignore a mutant without a reason', async () => {
  assert.deepEqual(await repositoryRefusals(ROOT), []);
});
