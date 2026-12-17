// Generates the styles of the map, dist/<theme>-<scheme>.json, from design/dist/schuss-theme.css,
// and the review page, review.html, which draws the reference resort with them.
//
//   node build.mjs [dir]           writes them into dir, style/ by default
//   node build.mjs --check [dir]   compares those of dir with what the build writes, byte for byte,
//                                  without writing
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { features } from './features.mjs';
import { review } from './review.mjs';
import { legend, palettes, style } from './style.mjs';

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
const HERE = dirname(fileURLToPath(import.meta.url));
const PALETTES = ['givre-light', 'givre-dark', 'poudreuse-light', 'poudreuse-dark'];

// The files of the build, path → text.
export function outputs() {
  const found = palettes(read('../design/dist/schuss-theme.css'));
  const bundle = JSON.parse(read('../fixtures/pralouvet-1850/bundle.json'));
  const styles = Object.fromEntries(PALETTES.map((name) => [name, style(...name.split('-'), found[name])]));
  const legends = Object.fromEntries(PALETTES.map((name) => [name, legend(name.split('-')[1], found[name], bundle.resort.difficulty_convention)]));
  return {
    ...Object.fromEntries(PALETTES.map((name) => [`dist/${name}.json`, `${JSON.stringify(styles[name], null, 2)}\n`])),
    'review.html': review(styles, features(bundle), bundle, found['givre-light'], legends),
  };
}

const text = (path) => (existsSync(path) ? readFileSync(path, 'utf8') : null);

// The command line: logs what it did and returns the exit code, 2 with its usage for an argument
// it does not know, before it writes anything.
export function main(args, { log = console.log } = {}) {
  const check = args[0] === '--check';
  const [dir = HERE, ...rest] = args.slice(check ? 1 : 0);
  if (rest.length > 0 || dir.startsWith('-')) {
    log('usage: node build.mjs [--check] [dir]');
    return 2;
  }
  const files = Object.entries(outputs());
  if (check) {
    const stale = files.filter(([path, expected]) => text(join(dir, path)) !== expected).map(([path]) => path);
    if (stale.length === 0) {
      log(`style: ${files.length} files up to date`);
      return 0;
    }
    log(`style: ${stale.join(', ')} not what the build writes: run npm --prefix style run build`);
    return 1;
  }
  for (const [path, expected] of files) {
    mkdirSync(dirname(join(dir, path)), { recursive: true });
    writeFileSync(join(dir, path), expected);
  }
  log(`style: ${files.length} files written`);
  return 0;
}

if (import.meta.main) process.exitCode = main(process.argv.slice(2));
