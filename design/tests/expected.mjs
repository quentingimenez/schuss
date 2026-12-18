// What design/dist/ holds besides the themes: the logo, the app icons and the pictograms, each
// with the size and the PNG colour type that its platform asks for. The sizes come from the
// documents cited here, never from the build. Imported by the tests, not a test itself.
import { existsSync, readFileSync } from 'node:fs';

// A file of the repository, found upwards: Stryker runs the tests from a copy of design/ in its
// sandbox.
function upwards(path, dir = new URL('../', import.meta.url)) {
  const file = new URL(path, dir);
  if (existsSync(file)) return readFileSync(file, 'utf8');
  const up = new URL('../', dir);
  if (up.href === dir.href) throw new Error(`no ${path} above design/`);
  return upwards(path, up);
}

const { $defs } = JSON.parse(upwards('contracts/bundle.schema.json'));
// The kinds of lifts and of places of the bundle (format 1): each has its pictogram.
export const LIFTS = $defs.lift.properties.kind.enum;
export const PLACES = $defs.poi.properties.kind.enum;
// The difficulties of the runs, null (unknown) apart: it has no pictogram.
export const DIFFICULTIES = $defs.run.properties.difficulty.enum.filter((difficulty) => difficulty !== null);
export const CONVENTIONS = $defs.resort.properties.difficulty_convention.enum;

// The level of each difficulty in each convention, read from the table of contracts/README.md,
// "La difficulté" (decision 0005): the colour and the shape go together. The table names the
// levels in French; a difficulty without a level ("aucun") is left out.
const LEVEL_NAMES = { vert: 'green', bleu: 'blue', rouge: 'red', noir: 'black', 'double noir': 'double_black', extrême: 'extreme', freeride: 'freeride', aucun: null };
function looks(readme) {
  const section = readme.split('\n### ').find((part) => part.startsWith('La difficulté\n'));
  if (section === undefined) throw new Error('contracts/README.md has no section "La difficulté"');
  const cells = (line) => line.split('|').slice(1, -1).map((cell) => cell.trim().replaceAll('`', ''));
  const [[, ...conventions], , ...rows] = section.split('\n').filter((line) => line.startsWith('|')).map(cells);
  const level = (name) => {
    if (!Object.hasOwn(LEVEL_NAMES, name)) throw new Error(`contracts/README.md: no level named ${JSON.stringify(name)}`);
    return LEVEL_NAMES[name];
  };
  return Object.fromEntries(
    conventions.map((convention, column) => [
      convention,
      Object.fromEntries(rows.map(([difficulty, ...names]) => [difficulty, level(names[column])]).filter(([, look]) => look !== null)),
    ]),
  );
}
export const LOOKS = looks(upwards('contracts/README.md'));
export const RUNS = ['green', 'blue', 'red', 'black', 'double_black', 'extreme', 'freeride'];
export const PALETTES = [
  ['givre', 'light'],
  ['givre', 'dark'],
  ['poudreuse', 'light'],
  ['poudreuse', 'dark'],
];
// Android, "Adaptive icons": each layer is 108 dp, at 1 px per dp in mdpi, then 1.5, 2, 3 and 4.
export const DENSITIES = [
  ['mdpi', 108],
  ['hdpi', 162],
  ['xhdpi', 216],
  ['xxhdpi', 324],
  ['xxxhdpi', 432],
];
export const RGB = 2;
export const RGBA = 6;

const IOS = 'icons/ios/AppIcon.appiconset';
// Each file: its path in dist/, and for a PNG its side in pixels and its colour type (PNG 1.2:
// 2 is RGB, opaque; 6 is RGBA).
export const ASSETS = [
  // The monogram comes whole, and small for 32 px and less.
  ...['schuss', 'monogram', 'monogram_small'].flatMap((logo) => [
    ...PALETTES.map(([theme, scheme]) => [`logo/${logo}_${theme}_${scheme}.svg`]),
    [`logo/${logo}_mono.svg`],
  ]),
  // Apple, Human Interface Guidelines, "App icons": one image of 1024 px for each appearance of
  // iOS 18, default, dark and tinted, with no transparency.
  [`${IOS}/Contents.json`],
  [`${IOS}/AppIcon-light.png`, 1024, RGB],
  [`${IOS}/AppIcon-dark.png`, 1024, RGB],
  [`${IOS}/AppIcon-tinted.png`, 1024, RGB],
  ['icons/android/res/mipmap-anydpi-v26/ic_launcher.xml'],
  ['icons/android/res/values/ic_launcher_background.xml'],
  ...DENSITIES.flatMap(([density, side]) =>
    ['foreground', 'monochrome'].map((layer) => [`icons/android/res/mipmap-${density}/ic_launcher_${layer}.png`, side, RGBA]),
  ),
  // The web: an SVG favicon with an ICO of 16, 32 and 48 px; the icons of the web app manifest,
  // 192 and 512 px, and a maskable one (web.dev, "Add a web app manifest"); the home screen
  // icon of Safari on iOS, 180 px (Apple, "Configuring Web Applications"), opaque.
  ['icons/web/favicon.svg'],
  ['icons/web/favicon.ico'],
  ['icons/web/icon-192.png', 192, RGBA],
  ['icons/web/icon-512.png', 512, RGBA],
  ['icons/web/icon-maskable-512.png', 512, RGB],
  ['icons/web/apple-touch-icon.png', 180, RGB],
  // SideStore reads AltStore sources, whose icon is shown in a circle (AltStore, "Make a
  // Source"); it gives no size: 512 px, opaque.
  ['icons/sidestore/source-icon.png', 512, RGB],
  ...[...LIFTS].sort().map((kind) => [`pictograms/lift_${kind}.svg`]),
  ...[...PLACES].sort().map((kind) => [`pictograms/place_${kind}.svg`]),
  ...RUNS.flatMap((run) => ['light', 'dark'].map((scheme) => [`pictograms/run_${run}_${scheme}.svg`])),
];
