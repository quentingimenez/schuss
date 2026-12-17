// The marks of the identity, from tokens.json, for dist/: the logo (with its wordmark, alone, and
// in one colour), the app icons of iOS, Android, the web and the SideStore source, and the
// pictograms (the lifts and places drawn in pictograms/, the levels of the runs).
// Decision 0001: the logo of Poudreuse, and Archivo for the titles. The icons take the colours of
// Givre, the default theme. Decision 0018: the pictograms draw the object itself. SVG goes through
// resvg (WebAssembly) and PNG through fast-png (pure JavaScript): the same bytes on every machine.
import { readdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

import { SCHEMES, THEMES } from './build.mjs';
import { resolve } from './gate.mjs';

const require = createRequire(import.meta.url);
// The disable below hides one mutant, as in build.mjs: an empty encoding gives a Buffer, which
// JSON.parse turns into text as UTF-8 too. Residual risk: none, tokens.json is UTF-8.
// Stryker disable next-line StringLiteral: equivalent, JSON.parse decodes a Buffer as UTF-8 too
const TOKENS = JSON.parse(readFileSync(new URL('tokens.json', import.meta.url), 'utf8'));
// The theme of the app icons.
const ICON_THEME = 'givre';
const PICTOGRAMS = new URL('pictograms/', import.meta.url);

let tools;
// The renderer, the PNG codec and the font reader, loaded once and only to make a mark: the
// command line of the build does without them when it refuses its arguments.
function load() {
  tools ??= (async () => {
    const [{ initWasm, Resvg }, { decode, encode }, { create }, { default: woff2 }] = await Promise.all([
      import('@resvg/resvg-wasm'),
      import('fast-png'),
      import('fontkit'),
      import('wawoff2'),
    ]);
    await initWasm(readFileSync(require.resolve('@resvg/resvg-wasm/index_bg.wasm')));
    return { Resvg, decode, encode, create, woff2 };
  })();
  return tools;
}

// A number with two decimals at most, as SVG takes it.
const n = (value) => String(Math.round(value * 100) / 100);
const svg = (width, height, body, more = '') =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${n(width)}" height="${n(height)}" viewBox="0 0 ${n(width)} ${n(height)}"${more}>\n${body}</svg>\n`;

// design/directions.html, monogram() of Poudreuse, in a box of 100: the trace of a run in powder,
// dots of 8.5 every 11.2, and a ring where it starts. For 32 px and less, the small monogram: the
// same trace in beads of 12 that touch, and a thicker ring, each a pixel wide or more at 16 px.
const WHOLE = { dot: 8.5, radius: 8.5, ring: 2.5 };
const SMALL = { dot: 12, radius: 10.5, ring: 6.5 };
const monogram = ({ ink, inside }, { dot, radius, ring } = WHOLE) =>
  `<path d="M73,17 C47,6 19,21 31,40 C40,54 67,47 73,63 C80,84 52,94 27,84" fill="none" stroke="${ink}" stroke-width="${dot}" stroke-linecap="round" stroke-dasharray="0 11.2"/>\n` +
  `<circle cx="73" cy="17" r="${radius}" fill="${inside}" stroke="${ink}" stroke-width="${ring}"/>\n`;

let truetype;
// Archivo at the coordinates of its axes. fontkit varies the advances of a WOFF2 (HVAR) but not
// its outlines (gvar): it reads its glyphs decoded in advance. So the WOFF2 goes back to the
// TrueType it was made from (wawoff2, the woff2 of Google), whose coordinates, set before any
// glyph is read, vary both.
export async function archivo(axes) {
  const { create, woff2 } = await load();
  truetype ??= woff2.decompress(readFileSync(require.resolve('@fontsource-variable/archivo/files/archivo-latin-standard-normal.woff2')));
  const font = create(Buffer.from(await truetype));
  font.variationCoords = font.fvar.axis.map((axis) => axes[axis.axisTag]);
  return font;
}

// "Schuss" as one path: Archivo at width 75 and weight 800 (the titles of Givre) and their
// tracking of -0.005 em, set as on the board, at 84/112 of the monogram and 22/112 from it, its
// capitals centred on it. Archivo is a TrueType font: its outlines are lines and quadratic curves
// only.
async function wordmark() {
  const font = await archivo({ wght: 800, wdth: 75 });
  const size = (100 * 84) / 112;
  const scale = size / font.unitsPerEm;
  const tracking = -0.005 * size;
  const baseline = 50 + (font.capHeight * scale) / 2;
  const LETTERS = { moveTo: 'M', lineTo: 'L', quadraticCurveTo: 'Q', closePath: 'Z' };
  let x = 100 + (100 * 22) / 112;
  const { glyphs, positions } = font.layout('Schuss');
  const d = glyphs.map((glyph, index) => {
    const left = x;
    x += positions[index].xAdvance * scale + tracking;
    return glyph.path.commands
      .map(({ command, args }) => LETTERS[command] + args.map((value, at) => n(at % 2 === 0 ? left + value * scale : baseline - value * scale)).join(' '))
      .join('');
  });
  return d.join('');
}

// The logo, drawn once to be measured: resvg draws it at 4 px per unit in a frame far too wide,
// and the frame ends past the word by the room that the monogram leaves on its left, its dots
// included.
async function logo() {
  const { Resvg } = await load();
  const d = await wordmark();
  const body = (paint) => `${monogram(paint)}<path d="${d}" fill="${paint.ink}"/>\n`;
  const { pixels, width } = render(Resvg, svg(1000, 100, body({ ink: BLACK, inside: BLACK })), 4000);
  // resvg premultiplies its pixels by their alpha: a clear pixel is 0 in each of its 4 bytes.
  const columns = new Set();
  pixels.forEach((value, at) => {
    if (value > 0) columns.add(Math.floor(at / 4) % width);
  });
  return { body, width: (Math.min(...columns) + Math.max(...columns) + 1) / 4 };
}

// A mark made once, the first time it is asked for.
function once(make) {
  let made;
  return () => (made ??= Promise.resolve().then(make));
}

// The logo in each palette, then in currentColor: the text, with the accent inside the ring. The
// monogram comes alone, whole and small.
function logos() {
  const word = once(logo);
  const paints = [
    ...THEMES.flatMap((theme) =>
      SCHEMES.map((scheme) => {
        const colour = (role) => resolve(TOKENS, `{color.${theme}.${scheme}.${role}}`);
        return [`${theme}_${scheme}`, { ink: colour('text'), inside: colour('accent') }];
      }),
    ),
    ['mono', { ink: 'currentColor', inside: 'currentColor' }],
  ];
  const label = ' role="img" aria-label="Schuss"';
  return [
    ...paints.map(([name, paint]) => [
      `logo/schuss_${name}.svg`,
      async () => {
        const { body, width } = await word();
        return svg(width, 100, body(paint), label);
      },
    ]),
    ...paints.map(([name, paint]) => [`logo/monogram_${name}.svg`, () => svg(100, 100, monogram(paint), label)]),
    ...paints.map(([name, paint]) => [`logo/monogram_small_${name}.svg`, () => svg(100, 100, monogram(paint, SMALL), label)]),
  ];
}

// The colours of each app icon: its ground (none for a layer), its ink, and the inside of the
// ring. As on the board: the text on the accent in light, the accent on black in dark; the
// tinted icon of iOS is grey, and a monochrome layer of Android is read for its alpha alone.
const BLACK = '#000000';
function inks() {
  const colour = (path) => resolve(TOKENS, `{color.${ICON_THEME}.${path}}`);
  const light = { ground: colour('light.accent'), ink: colour('light.onAccent'), inside: colour('light.onAccent') };
  return {
    light,
    dark: { ground: colour('dark.bg'), ink: colour('dark.accent'), inside: colour('dark.bg') },
    tinted: { ground: BLACK, ink: '#FFFFFF', inside: BLACK },
    foreground: { ...light, ground: 'none' },
    monochrome: { ground: 'none', ink: BLACK, inside: BLACK },
  };
}

// An app icon: the monogram at 70 % of the visible icon, in the middle of a canvas; the board's
// icons round their corners by 22.4 %. Android shows 72 dp of its layers of 108 dp. A favicon is
// drawn at 32 px and less: its monogram is the small one.
export function icon(variant, { canvas = 100, box = 70, round = false, small = false } = {}) {
  const { ground, ...paint } = inks()[variant];
  const corner = round ? ' rx="22.4"' : '';
  const back = `<rect width="${canvas}" height="${canvas}"${corner} fill="${ground}"/>\n`;
  const offset = n((canvas - box) / 2);
  return svg(canvas, canvas, `${back}<g transform="translate(${offset} ${offset}) scale(${n(box / 100)})">\n${monogram(paint, small ? SMALL : WHOLE)}</g>\n`);
}
const ANDROID = { canvas: 108, box: (70 * 72) / 100 };

const render = (Resvg, text, width) => new Resvg(text, { fitTo: { mode: 'width', value: width } }).render();

// An SVG drawn at `width` px: its width, height and straight RGBA pixels.
export async function rasterize(text, width) {
  const { Resvg, decode } = await load();
  return decode(render(Resvg, text, width).asPng());
}

// A square PNG of `side` px: RGBA as resvg writes it, or RGB for an icon that must be opaque.
// resvg's pixels are premultiplied by their alpha, so where it is full they are the colours.
export async function png(text, side, opaque) {
  const { Resvg, encode } = await load();
  const image = render(Resvg, text, side);
  if (!opaque) return image.asPng();
  const rgba = image.pixels;
  const rgb = new Uint8Array((rgba.length / 4) * 3);
  for (let from = 0, to = 0; from < rgba.length; from += 4, to += 3) {
    if (rgba[from + 3] !== 255) throw new Error('an opaque icon with a clear pixel');
    rgb[to] = rgba[from];
    rgb[to + 1] = rgba[from + 1];
    rgb[to + 2] = rgba[from + 2];
  }
  return encode({ width: side, height: side, data: rgb, channels: 3, depth: 8 });
}

// An ICO file of PNG images: its header, one entry per image (side, 1 plane, 32 bits, length,
// offset), then the images.
function ico(images) {
  const head = Buffer.alloc(6 + 16 * images.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(images.length, 4);
  let offset = head.length;
  for (const [index, [side, image]] of images.entries()) {
    const at = 6 + 16 * index;
    head.writeUInt8(side, at);
    head.writeUInt8(side, at + 1);
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(image.length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += image.length;
  }
  return Buffer.concat([head, ...images.map(([, image]) => image)]);
}

// A PNG of dist/: the SVG it is drawn from, its side in pixels, and whether it must be opaque.
const picture = (svg, side, opaque) => ({ svg, side, opaque });

// The app icons: iOS (Xcode 16, one image per appearance), Android (an adaptive icon, its layers
// in each density), the web, and the SideStore source.
function icons() {
  const ios = 'icons/ios/AppIcon.appiconset';
  const appearance = (value) => ({ appearances: [{ appearance: 'luminosity', value }] });
  const catalog = {
    images: [
      { filename: 'AppIcon-light.png', idiom: 'universal', platform: 'ios', size: '1024x1024' },
      { ...appearance('dark'), filename: 'AppIcon-dark.png', idiom: 'universal', platform: 'ios', size: '1024x1024' },
      { ...appearance('tinted'), filename: 'AppIcon-tinted.png', idiom: 'universal', platform: 'ios', size: '1024x1024' },
    ],
    info: { author: 'xcode', version: 1 },
  };
  const xml = '<?xml version="1.0" encoding="utf-8"?>\n';
  const light = icon('light');
  const round = icon('light', { round: true });
  const favicon = icon('light', { round: true, small: true });
  const densities = [['mdpi', 108], ['hdpi', 162], ['xhdpi', 216], ['xxhdpi', 324], ['xxxhdpi', 432]];
  return [
    [`${ios}/Contents.json`, () => `${JSON.stringify(catalog, null, 2)}\n`],
    ...['light', 'dark', 'tinted'].map((variant) => [`${ios}/AppIcon-${variant}.png`, picture(icon(variant), 1024, true)]),
    [
      'icons/android/res/mipmap-anydpi-v26/ic_launcher.xml',
      () =>
        `${xml}<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n` +
        '    <background android:drawable="@color/ic_launcher_background" />\n' +
        '    <foreground android:drawable="@mipmap/ic_launcher_foreground" />\n' +
        '    <monochrome android:drawable="@mipmap/ic_launcher_monochrome" />\n</adaptive-icon>\n',
    ],
    [
      'icons/android/res/values/ic_launcher_background.xml',
      () => `${xml}<resources>\n    <color name="ic_launcher_background">${inks().light.ground}</color>\n</resources>\n`,
    ],
    ...densities.flatMap(([density, side]) =>
      ['foreground', 'monochrome'].map((layer) => [`icons/android/res/mipmap-${density}/ic_launcher_${layer}.png`, picture(icon(layer, ANDROID), side, false)]),
    ),
    ['icons/web/favicon.svg', () => favicon],
    ['icons/web/favicon.ico', async () => ico(await Promise.all([16, 32, 48].map(async (side) => [side, await png(side <= 32 ? favicon : round, side, false)])))],
    ['icons/web/icon-192.png', picture(round, 192, false)],
    ['icons/web/icon-512.png', picture(round, 512, false)],
    // The maskable icon and the source of SideStore are the same image.
    ['icons/web/icon-maskable-512.png', picture(light, 512, true)],
    ['icons/web/apple-touch-icon.png', picture(light, 180, true)],
    ['icons/sidestore/source-icon.png', picture(light, 512, true)],
  ];
}

// A diamond centred on (x, y), its corners `h` from its centre.
const diamond = (x, y, h) => `<polygon points="${[[x, y - h], [x + h, y], [x, y + h], [x - h, y]].map((point) => point.map(n).join(',')).join(' ')}"`;

// The levels of the runs in a box of 24, chosen on the sheets of 16 and 17 December 2026, each in
// a shape that reads without its colour (design/directions.html, pictoShape, s = 22 for the
// triangle and the diamond). The circle is 17.2 across in a square of 18: a fifth of the square
// stays outside it, so that the two read apart in grey. In dark, a black shape is the casing of
// the map with the black 2 units inside its edge: a corner moves in by 2√2, and the shape keeps
// the silhouette of light. The bang of the extreme is in the casing too. The freeride is yellow,
// with an outline and the track of a skier in the black.
const INSET = 2 * Math.SQRT2;
const LEVELS = {
  green: ({ green }) => `<circle cx="12" cy="12" r="8.6" fill="${green}"/>\n`,
  blue: ({ blue }) => `<rect x="3" y="3" width="18" height="18" rx="1" fill="${blue}"/>\n`,
  red: ({ red }) => `<polygon points="12,2.54 21.68,19.7 2.32,19.7" fill="${red}"/>\n`,
  black: (paint) => blacks(paint, [12, 12, 10.34]),
  double_black: (paint) => blacks(paint, [6.6, 12, 5.4], [17.4, 12, 5.4]),
  extreme: (paint) => {
    const bang = paint.casing ?? paint.black;
    return `${blacks(paint, [5.2, 12, 4.6], [18.8, 12, 4.6])}<rect x="10.8" y="4.6" width="2.4" height="9.6" rx="1.2" fill="${bang}"/>\n<circle cx="12" cy="18.2" r="1.5" fill="${bang}"/>\n`;
  },
  freeride: ({ freeride, black }) =>
    `${diamond(12, 12, 9.6)} fill="${freeride}" stroke="${black}" stroke-width="2" stroke-linejoin="round"/>\n` +
    `<path d="M13.6 6.4c-2.4.6-3.6 2-2 3.4 1.6 1.4 3.4 2 1.6 4.3-.7.9-1.8 1.6-3 2.2" fill="none" stroke="${black}" stroke-width="2" stroke-linecap="round"/>\n`,
};
function blacks({ black, casing }, ...shapes) {
  return shapes
    .map(([x, y, h]) => (casing === undefined ? `${diamond(x, y, h)} fill="${black}"/>\n` : `${diamond(x, y, h)} fill="${casing}"/>\n${diamond(x, y, h - INSET)} fill="${black}"/>\n`))
    .join('');
}

// The pictograms: those drawn in pictograms/, as they are and in name order whatever order the
// file system lists them in, then each level in light and dark.
export function pictograms(names = readdirSync(PICTOGRAMS)) {
  const drawn = [...names].sort().map((name) => [`pictograms/${name}`, () => readFileSync(new URL(name, PICTOGRAMS))]);
  const levels = Object.entries(LEVELS).flatMap(([level, draw]) =>
    SCHEMES.map((scheme) => {
      const colour = (name) => resolve(TOKENS, `{color.run.${scheme}.${name}}`);
      const paint = Object.fromEntries(['green', 'blue', 'red', 'black', 'freeride'].map((name) => [name, colour(name)]));
      if (scheme === 'dark') paint.casing = colour('casingBlack');
      return [`pictograms/run_${level}_${scheme}.svg`, () => svg(24, 24, draw(paint))];
    }),
  );
  return [...drawn, ...levels];
}

// The PNGs of dist/, path → what each is drawn from: its SVG, its side and whether it is opaque.
export const pictures = () => new Map(icons().filter(([, make]) => typeof make !== 'function'));

let made;
// Every mark, path in dist/ → a function that makes it once, in a stable order: a PNG is its SVG
// drawn at its side. The names come without making anything: checking a dist/ that is missing
// draws nothing.
export function marks() {
  made ??= [...logos(), ...icons(), ...pictograms()].map(([name, make]) => [name, once(typeof make === 'function' ? make : () => png(make.svg, make.side, make.opaque))]);
  return made;
}

// Every mark, path in dist/ → text or bytes, in the same order.
export async function assets() {
  return new Map(await Promise.all(marks().map(async ([name, make]) => [name, await make()])));
}
