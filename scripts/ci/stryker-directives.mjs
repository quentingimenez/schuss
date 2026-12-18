// What may make Stryker ignore a mutant, in every file of the repository, committed or not: run
// by the repo checks and `cargo xtask verify` through scripts/ci/tests/stryker-directives.test.mjs.
//
// Why: kill or justify (docs/verification.md) lets a mutant that no test can kill be ignored by
// a comment that names its mutator and says why, on the line above the code. Stryker also reads
// `disable all`, a disable without `next-line` that runs to the end of the file, a directive in
// a block comment or after code, a directive with no reason; and its configs can exclude
// mutators, files or mutants, lower the score that breaks, load an ignorer, or skip the
// mutation altogether. Each of those hides mutants without a word, and a score of 100 % with it.
//
// Rules:
// - the comments of a script or source are read by Babel, with the options of the parsers of
//   Stryker, so a string is never taken for a comment and a comment is never missed;
// - a comment is a directive when its text starts with `Stryker disable` or `Stryker restore`,
//   in any case and spacing (wider than what Stryker reads, never narrower);
// - a directive passes only as `// Stryker disable next-line <Mutator>: <reason>`, a line
//   comment alone on its line, each mutator one of Stryker's, and a reason that holds a letter;
// - a file the parser cannot read is refused: its comments would go unchecked;
// - a markup file that Stryker parses (HTML, Vue, Svelte) holds no directive at all;
// - a Stryker config uses only the options of CONFIG_OPTIONS, breaks below 100, loads only the
//   runners and checkers of Stryker, and excludes from `mutate` only a Stryker config;
// - its `ignorePatterns`, which leave paths out of the sandbox, name only plain paths from the
//   directory of the config, each outside the first directory of every pattern of `mutate`, and
//   only when `mutate` names plain first directories: an ignored file is never mutated;
// - a package.json script that runs Stryker is `stryker run`, nothing more;
// - nothing configures Babel (a Babel config file or a `babel` key in a package.json), which
//   would change what the parser of Stryker reads.

import { parse } from '@babel/parser';
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { basename, extname, join } from 'node:path';
import { pathToFileURL } from 'node:url';

// The mutators of Stryker 10.1.1, as its instrumenter names them.
export const MUTATORS = new Set([
  'ArithmeticOperator',
  'ArrayDeclaration',
  'ArrowFunction',
  'AssignmentOperator',
  'BlockStatement',
  'BooleanLiteral',
  'CallExpression',
  'ConditionalExpression',
  'EqualityOperator',
  'LogicalOperator',
  'MethodExpression',
  'ObjectLiteral',
  'OptionalChaining',
  'Regex',
  'StringLiteral',
  'UnaryOperator',
  'UpdateOperator',
]);

const WHY = 'a Stryker directive must be `// Stryker disable next-line <Mutator>: <reason>`, alone on its line';
const MARKUP_WHY = 'a markup file holds no Stryker directive: Stryker reads those of its <script> blocks';
const DIRECTIVE = /^\s*stryker\s+(?:disable|restore)\b/i;
const MARKUP_DIRECTIVE = /stryker\s+(?:disable|restore)\b/i;
const VALID = /^ Stryker disable next-line ([A-Za-z]+(?:,[A-Za-z]+)*): (?=.*[A-Za-z])\S/;

// The syntax of each extension, with the plugins of the parsers of Stryker 10.1.1: js-parser.js
// for JavaScript (less importMeta, which Babel 8 reads without a plugin), ts-parser.js
// (TypeScript, legacy decorators, React for .tsx) for TypeScript.
const JAVASCRIPT = [
  'doExpressions',
  'exportDefaultFrom',
  'functionBind',
  'functionSent',
  ['pipelineOperator', { proposal: 'fsharp' }],
  'throwExpressions',
  'v8intrinsic',
  'partialApplication',
  'decorators',
  'jsx',
];
const TYPESCRIPT = ['typescript', 'decorators-legacy'];
const SYNTAX = new Map([
  ['.js', JAVASCRIPT],
  ['.mjs', JAVASCRIPT],
  ['.cjs', JAVASCRIPT],
  ['.jsx', JAVASCRIPT],
  ['.ts', TYPESCRIPT],
  ['.mts', TYPESCRIPT],
  ['.cts', TYPESCRIPT],
  ['.tsx', [...TYPESCRIPT, 'jsx']],
]);
const MARKUP = new Set(['.html', '.htm', '.vue', '.svelte']);

// The options of a Stryker config that cannot hide a mutant, the plugins it may load, and the
// names of the files Stryker reads its config and Babel its config from.
const CONFIG_OPTIONS = new Set([
  '$schema',
  'mutate',
  'testRunner',
  'plugins',
  'commandRunner',
  'vitest',
  'checkers',
  'tsconfigFile',
  'coverageAnalysis',
  'reporters',
  'jsonReporter',
  'htmlReporter',
  'thresholds',
  'inPlace',
  'ignorePatterns',
  'tempDirName',
  'concurrency',
  'timeoutMS',
  'timeoutFactor',
]);
const PLUGIN = /^@stryker-mutator\/[a-z]+-(?:runner|checker)$/;
// A path that ignorePatterns may leave out: from the directory of the config (a leading slash,
// without which Stryker matches the name at any depth), in segments without a glob, `.` or `..`.
const IGNORED_PATH = /^(?:\/(?!\.\.?(?:\/|$))[\w.-]+)+$/;
// A first directory of a pattern of mutate that is a plain name: no glob, `.`, `..` or range.
const PLAIN = /^\w[\w.-]*$/;
const STRYKER_CONFIG = /^\.?stryker\.conf(?:ig)?\.(?:json|[cm]?js)$/;
const BABEL_CONFIG = /^(?:babel\.config\.(?:json|[cm]?[jt]s)|\.babelrc(?:\.json|\.[cm]?js)?)$/;

// The refusals of one file, `<path>:<line>: <why>`, in the order of the file.
export function directiveRefusals(path, text) {
  const extension = extname(path).toLowerCase();
  if (MARKUP.has(extension)) {
    return text
      .split('\n')
      .flatMap((line, index) => (MARKUP_DIRECTIVE.test(line) ? [`${path}:${index + 1}: ${MARKUP_WHY}`] : []));
  }
  let comments;
  try {
    ({ comments } = parse(text, { sourceType: 'module', plugins: SYNTAX.get(extension) }));
  } catch (error) {
    return [`${path}: Babel cannot parse it: ${error.message}`];
  }
  return comments
    .filter((comment) => DIRECTIVE.test(comment.value))
    .filter((comment) => {
      const before = text.slice(comment.start - comment.loc.start.column, comment.start);
      const valid = VALID.exec(comment.value);
      return (
        comment.type !== 'CommentLine' ||
        before.trim() !== '' ||
        valid === null ||
        !valid[1].split(',').every((name) => MUTATORS.has(name))
      );
    })
    .map((comment) => `${path}:${comment.loc.start.line}: ${WHY}`);
}

// The refusals of a Stryker config, as its file exports it.
export function configRefusals(path, config) {
  const refusals = Object.keys(config)
    .filter((option) => !CONFIG_OPTIONS.has(option))
    .map((option) => `${path}: the Stryker option ${option} is not allowed: only those that cannot hide mutants are`);
  if (config.thresholds?.break !== 100) refusals.push(`${path}: thresholds.break must be 100`);
  for (const plugin of config.plugins ?? []) {
    if (!PLUGIN.test(plugin)) refusals.push(`${path}: the Stryker plugin ${plugin} is not a runner or checker of Stryker`);
  }
  for (const pattern of Object.values(config.mutate ?? {})) {
    if (pattern.startsWith('!') && !STRYKER_CONFIG.test(basename(pattern.slice(1)))) {
      refusals.push(`${path}: mutate may exclude its own config only, not ${pattern}`);
    }
  }
  // Mutate reaches into the first directory of each pattern it keeps, or anywhere when that
  // directory is not a plain name: an ignored path stays out of all of them.
  const mutated = Object.values(config.mutate ?? {})
    .filter((pattern) => !pattern.startsWith('!'))
    .map((pattern) => pattern.split('/')[0]);
  for (const pattern of Object.values(config.ignorePatterns ?? {})) {
    if (!IGNORED_PATH.test(pattern)) {
      refusals.push(`${path}: ignorePatterns may name only a path from the directory of the config, without a glob, not ${pattern}`);
    } else if (mutated.length === 0 || mutated.some((first) => !PLAIN.test(first) || pattern.split('/')[1] === first)) {
      refusals.push(`${path}: ignorePatterns may not reach into the directories that mutate names, as ${pattern} does`);
    }
  }
  return refusals;
}

// The refusals of a package.json: its scripts that run Stryker, and a Babel config in it.
export function packageRefusals(path, manifest) {
  const refusals = Object.entries(manifest.scripts ?? {})
    .filter(([, command]) => /\bstryker\b/.test(command) && command !== 'stryker run')
    .map(([name]) => `${path}: the script ${name} runs Stryker otherwise than \`stryker run\``);
  if ('babel' in manifest) refusals.push(`${path}: a babel key changes what Stryker parses`);
  return refusals;
}

// The refusals of the file at `path` of the repository at `root`, by what the file is.
async function fileRefusals(root, path) {
  const name = basename(path);
  const file = join(root, path);
  const refusals = [];
  if (SYNTAX.has(extname(path).toLowerCase()) || MARKUP.has(extname(path).toLowerCase())) {
    refusals.push(...directiveRefusals(path, readFileSync(file, 'utf8')));
  }
  if (STRYKER_CONFIG.test(name)) {
    const config = name.endsWith('.json')
      ? JSON.parse(readFileSync(file))
      : (await import(pathToFileURL(file))).default;
    refusals.push(...configRefusals(path, config));
  }
  if (name === 'package.json') refusals.push(...packageRefusals(path, JSON.parse(readFileSync(file))));
  if (BABEL_CONFIG.test(name)) refusals.push(`${path}: a Babel config changes what Stryker parses`);
  return refusals;
}

// The refusals of every file of the repository at `root`, tracked or not ignored, in the order
// of git; a file deleted from the work tree is skipped. The empty name after the last NUL of the
// list names the root itself, which is no file of any kind here.
export async function repositoryRefusals(root) {
  const listed = spawnSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard'], {
    cwd: root,
    encoding: 'utf8',
  });
  if (listed.status !== 0) throw new Error(`git ls-files failed: ${listed.stderr.trim()}`);
  const paths = listed.stdout.split('\0').filter((path) => existsSync(join(root, path)));
  return (await Promise.all(paths.map((path) => fileRefusals(root, path)))).flat();
}
