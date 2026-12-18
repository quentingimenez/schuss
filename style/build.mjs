// Generates the styles of the map, dist/<theme>-<scheme>.json, from design/dist/schuss-theme.css,
// and the review page, review.html, which draws the reference resort with them and with the
// pictograms of design/dist/pictograms.
//
//   node build.mjs [dir]           writes them into dir, style/ by default
//   node build.mjs --check [dir]   compares those of dir with what the build writes, byte for byte,
//                                  without writing
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { features } from './features.mjs';
import { images, review } from './review.mjs';
import { legend, palettes, style } from './style.mjs';

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8');
const HERE = dirname(fileURLToPath(import.meta.url));
const PALETTES = ['givre-light', 'givre-dark', 'poudreuse-light', 'poudreuse-dark'];
// The scheme of a palette, light or dark.
const schemeOf = (name) => name.split('-')[1];
// The drawings of the pictograms, which the apps add to the map too (decision 0016).
export const PICTOGRAMS = join(HERE, '../design/dist/pictograms');

// The drawings of the directory `dir`, file name → text: none while it does not exist, as
// design/dist/pictograms until the design lane adds it.
export function pictograms(dir) {
  if (!existsSync(dir)) return {};
  return Object.fromEntries(readdirSync(dir).map((name) => [name, readFileSync(join(dir, name), 'utf8')]));
}

// The files of the build, path → text, with the drawings of the directory `dir`.
export function outputs(dir = PICTOGRAMS) {
  const found = palettes(read('../design/dist/schuss-theme.css'));
  const bundle = JSON.parse(read('../fixtures/pralouvet-1850/bundle.json'));
  const drawings = pictograms(dir);
  const styles = Object.fromEntries(PALETTES.map((name) => [name, style(...name.split('-'), found[name])]));
  const legends = Object.fromEntries(PALETTES.map((name) => [name, legend(schemeOf(name), found[name], bundle.resort.difficulty_convention)]));
  // The drawings in the scheme of each map, the one-colour ones in the ink of its places.
  const pictures = Object.fromEntries(PALETTES.map((name) => [name, images(drawings, schemeOf(name), found[name].poiFg)]));
  return {
    ...Object.fromEntries(PALETTES.map((name) => [`dist/${name}.json`, `${JSON.stringify(styles[name], null, 2)}\n`])),
    'review.html': review(styles, features(bundle), bundle, found['givre-light'], legends, pictures),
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
