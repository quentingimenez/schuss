// The logo and the app icons (marks.mjs): the size and the format of each file, the safe zones of
// the masked icons, and the contrast of every mark on its grounds in the four palettes.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { decode } from 'fast-png';

import { contrastRatio } from '../color.mjs';
import { resolve } from '../gate.mjs';
import { archivo, assets, icon, pictures, png, rasterize } from '../marks.mjs';
import { ASSETS, DENSITIES, PALETTES, RGB, RGBA } from './expected.mjs';

const read = (name) => JSON.parse(readFileSync(new URL(`../${name}`, import.meta.url), 'utf8'));
const TOKENS = read('tokens.json');
// WCAG 2.1, 1.4.11 Non-text Contrast: 3:1 for a graphic against what is next to it.
const GRAPHIC = read('checks.json').levels.graphic;
const colour = (path) => resolve(TOKENS, `{color.${path}}`);
// Every mark, drawn once at its full size for all the tests; a test that draws a PNG again to
// read its pixels draws its SVG at the smallest size that shows what it checks.
const FILES = await assets();
const PICTURES = pictures();
const draw = async (name, side) => pixels(await png(PICTURES.get(name).svg, side, PICTURES.get(name).opaque));
const text = (name) => Buffer.from(FILES.get(name)).toString('utf8');
const hex = (value) => `#${value.toString(16).padStart(6, '0').toUpperCase()}`;
const IOS = 'icons/ios/AppIcon.appiconset';

// The shapes of an SVG in order, each with its attributes.
const shapes = (svg) =>
  [...svg.matchAll(/<(path|circle|rect|polygon)\b([^>]*?)\/>/g)].map(([, tag, body]) => ({
    tag,
    ...Object.fromEntries([...body.matchAll(/([a-z-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value])),
  }));
// What a shape shows against the ground: its stroke if it has one, else its fill.
const outer = (shape) => (shape.stroke !== undefined && shape.stroke !== 'none' ? shape.stroke : shape.fill);

// The pixels of an image as [width, colour of each pixel, alpha of each pixel].
// A colour is a number, 0xRRGGBB.
function pixels(png) {
  const { width, data, channels } = decode(png);
  const colours = new Uint32Array(data.length / channels);
  const alphas = new Uint8Array(colours.length).fill(255);
  for (let index = 0, at = 0; index < colours.length; index += 1, at += channels) {
    colours[index] = (data[at] << 16) | (data[at + 1] << 8) | data[at + 2];
    if (channels === 4) alphas[index] = data[at + 3];
  }
  return { width, colours, alphas };
}

// The colours that cover at least `share` of an image, most common first, in hex. A row of the
// same colour is counted at once.
function main(colours, share) {
  const counts = new Map();
  for (let start = 0, end = 1; start < colours.length; start = end, end += 1) {
    while (end < colours.length && colours[end] === colours[start]) end += 1;
    counts.set(colours[start], (counts.get(colours[start]) ?? 0) + end - start);
  }
  return [...counts].filter(([, count]) => count >= share * colours.length).sort((a, b) => b[1] - a[1]).map(([value]) => hex(value));
}

// The ink of an SVG drawn at `width` px: 1 where a pixel is more than half covered, else 0.
async function ink(svg, width) {
  const { data } = await rasterize(svg, width);
  const found = new Uint8Array(data.length / 4);
  for (let index = 0; index < found.length; index += 1) found[index] = data[index * 4 + 3] > 127 ? 1 : 0;
  return found;
}

// The pieces of ink that touch one another, side by side or above and below.
function pieces(drawn, width) {
  const seen = new Uint8Array(drawn.length);
  let count = 0;
  for (let start = 0; start < drawn.length; start += 1) {
    if (!drawn[start] || seen[start]) continue;
    count += 1;
    seen[start] = 1;
    for (const stack = [start]; stack.length > 0; ) {
      const at = stack.pop();
      const x = at % width;
      for (const next of [x > 0 ? at - 1 : -1, x < width - 1 ? at + 1 : -1, at - width, at + width]) {
        if (next >= 0 && next < drawn.length && drawn[next] && !seen[next]) {
          seen[next] = 1;
          stack.push(next);
        }
      }
    }
  }
  return count;
}

test('the build writes the logo and the app icons, each in its format and size', () => {
  assert.deepEqual([...FILES.keys()], ASSETS.map(([name]) => name));
  for (const [name, side, type] of ASSETS) {
    const bytes = Buffer.from(FILES.get(name));
    if (name.endsWith('.png')) {
      // PNG 1.2: the signature, then IHDR: width, height, bit depth 8, colour type.
      assert.equal(bytes.subarray(0, 8).toString('hex'), '89504e470d0a1a0a', name);
      assert.equal(bytes.subarray(12, 16).toString('latin1'), 'IHDR', name);
      assert.deepEqual([bytes.readUInt32BE(16), bytes.readUInt32BE(20), bytes[24], bytes[25]], [side, side, 8, type], name);
    } else if (name.endsWith('.svg')) {
      assert.match(bytes.toString('utf8'), /^<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg" width="[\d.]+" height="[\d.]+" viewBox="0 0 [\d.]+ [\d.]+"[ >]/, name);
    } else if (name.endsWith('.ico')) {
      // ICO: reserved 0, type 1, three images of 16, 32 and 48 px, each a PNG.
      assert.deepEqual([bytes.readUInt16LE(0), bytes.readUInt16LE(2), bytes.readUInt16LE(4)], [0, 1, 3]);
      for (const [index, size] of [16, 32, 48].entries()) {
        const entry = 6 + 16 * index;
        const [length, offset] = [bytes.readUInt32LE(entry + 8), bytes.readUInt32LE(entry + 12)];
        assert.deepEqual([bytes[entry], bytes[entry + 1], bytes.readUInt16LE(entry + 4), bytes.readUInt16LE(entry + 6)], [size, size, 1, 32]);
        const image = decode(bytes.subarray(offset, offset + length));
        assert.deepEqual([image.width, image.height, image.channels], [size, size, 4]);
      }
    }
  }
  // Each PNG is drawn from an SVG at its side, opaque if its platform asks for it.
  const pngs = ASSETS.filter(([name]) => name.endsWith('.png'));
  assert.deepEqual([...PICTURES.keys()], pngs.map(([name]) => name));
  for (const [name, side, type] of pngs) assert.deepEqual([PICTURES.get(name).side, PICTURES.get(name).opaque ? RGB : RGBA], [side, type], name);
});

test('a PNG of dist/ is its SVG drawn at its side, with or without its alpha', async () => {
  for (const name of ['icons/web/apple-touch-icon.png', 'icons/web/icon-192.png']) {
    const { svg, side, opaque } = PICTURES.get(name);
    const file = decode(FILES.get(name));
    const drawn = await rasterize(svg, side);
    const channels = opaque ? 3 : 4;
    assert.deepEqual([file.width, file.channels], [side, channels], name);
    const expected = drawn.data.filter((_, index) => index % 4 < channels);
    assert.ok(Buffer.from(file.data).equals(Buffer.from(expected)), name);
  }
});

test('the asset catalog of iOS and the adaptive icon of Android name their layers', () => {
  // Xcode 16: one universal image of 1024 per appearance, none for the default one, and the
  // author and version that Xcode writes in every catalog.
  const image = (filename, value) => ({
    ...(value === undefined ? {} : { appearances: [{ appearance: 'luminosity', value }] }),
    filename,
    idiom: 'universal',
    platform: 'ios',
    size: '1024x1024',
  });
  assert.deepEqual(JSON.parse(text(`${IOS}/Contents.json`)), {
    images: [image('AppIcon-light.png'), image('AppIcon-dark.png', 'dark'), image('AppIcon-tinted.png', 'tinted')],
    info: { author: 'xcode', version: 1 },
  });
  // Android reads resources in XML 1.0, UTF-8.
  for (const name of ['icons/android/res/mipmap-anydpi-v26/ic_launcher.xml', 'icons/android/res/values/ic_launcher_background.xml']) {
    assert.ok(text(name).startsWith('<?xml version="1.0" encoding="utf-8"?>\n<') && text(name).endsWith('>\n'), name);
  }
  const adaptive = text('icons/android/res/mipmap-anydpi-v26/ic_launcher.xml');
  for (const line of [
    '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">',
    '    <background android:drawable="@color/ic_launcher_background" />',
    '    <foreground android:drawable="@mipmap/ic_launcher_foreground" />',
    '    <monochrome android:drawable="@mipmap/ic_launcher_monochrome" />',
  ]) {
    assert.ok(adaptive.includes(`\n${line}\n`), line);
  }
  // The background is the accent of Givre, the default theme, as on the light icon.
  assert.ok(text('icons/android/res/values/ic_launcher_background.xml').endsWith(`\n<resources>\n    <color name="ic_launcher_background">${colour('givre.light.accent')}</color>\n</resources>\n`));
});

test('the icons are those of the board: the monogram on the accent in light, the accent on black in dark, grey when tinted', async () => {
  // At 64 px, an edge colour blended by the antialiasing covers less than 1 % of the icon.
  const light = await draw(`${IOS}/AppIcon-light.png`, 64);
  assert.deepEqual(main(light.colours, 0.01), [colour('givre.light.accent'), colour('givre.light.onAccent')]);
  const dark = await draw(`${IOS}/AppIcon-dark.png`, 64);
  assert.deepEqual(main(dark.colours, 0.01), [colour('givre.dark.bg'), colour('givre.dark.accent')]);
  const tinted = await draw(`${IOS}/AppIcon-tinted.png`, 64);
  assert.deepEqual(main(tinted.colours, 0.01), ['#000000', '#FFFFFF']);
  assert.ok(tinted.colours.every((value) => value >> 16 === ((value >> 8) & 255) && value >> 16 === (value & 255)));
  // The other icons are the light one: the PWA, the home screen of Safari, the SideStore source.
  for (const name of ['icons/web/icon-maskable-512.png', 'icons/web/apple-touch-icon.png', 'icons/sidestore/source-icon.png']) {
    assert.deepEqual(main((await draw(name, 64)).colours, 0.01), main(light.colours, 0.01), name);
  }
  // The icons of the manifest and the favicon have round corners, as on the board: their
  // corners are clear, their middle is the accent.
  for (const name of ['icons/web/icon-192.png', 'icons/web/icon-512.png']) {
    const { width, colours, alphas } = await draw(name, 64);
    assert.deepEqual([alphas[0], alphas[width - 1], alphas.at(-1)], [0, 0, 0], name);
    assert.equal(hex(colours[width * Math.round(width / 2) + Math.round(width * 0.1)]), colour('givre.light.accent'), name);
  }
  assert.match(text('icons/web/favicon.svg'), new RegExp(`<rect width="100" height="100" rx="22.4" fill="${colour('givre.light.accent')}"/>`));
});

test('an icon that must be opaque refuses a clear pixel, and a layer keeps its alpha', async () => {
  // A square of 4 px, red on its left half, clear on its right half; then red with a blue column.
  const square = (body) => `<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4" viewBox="0 0 4 4">${body}</svg>`;
  const half = square('<rect width="2" height="4" fill="#FF0000"/>');
  await assert.rejects(png(half, 4, true), { message: 'an opaque icon with a clear pixel' });
  const layer = decode(await png(half, 4, false));
  assert.deepEqual([layer.width, layer.channels, [...layer.data.subarray(0, 16)]], [4, 4, [255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0]]);
  const full = decode(await png(square('<rect width="4" height="4" fill="#FF0000"/><rect x="3" width="1" height="4" fill="#0000FF"/>'), 4, true));
  assert.deepEqual([full.width, full.channels, [...full.data.subarray(36, 48)]], [4, 3, [255, 0, 0, 255, 0, 0, 255, 0, 0, 0, 0, 255]]);
});

test('the masked icons keep the monogram inside their safe zone', async () => {
  // [file, radius of the safe zone as a share of the side, clear around the monogram]: Android
  // keeps a circle of 66 dp in the middle of its 108 dp layers, and draws them over the
  // background layer ("Adaptive icons"); a maskable icon a circle of 2/5 of its side (W3C, Web
  // Application Manifest, "Icon masks"); an AltStore source shows its icon in a circle.
  const zones = [
    ...DENSITIES.flatMap(([density]) => ['foreground', 'monochrome'].map((layer) => [`icons/android/res/mipmap-${density}/ic_launcher_${layer}.png`, 33 / 108, true])),
    ['icons/web/icon-maskable-512.png', 2 / 5, false],
    ['icons/sidestore/source-icon.png', 1 / 2, false],
  ];
  // Each drawn at 108 px, the side of the layers of Android in mdpi.
  for (const [name, share, clear] of zones) {
    const { width, colours, alphas } = await draw(name, 108);
    assert.equal(alphas[0], clear ? 0 : 255, name);
    const ground = clear ? null : colours[0];
    const centre = width / 2;
    let farthest = 0;
    let drawn = 0;
    for (let index = 0; index < colours.length; index += 1) {
      if (ground === null ? alphas[index] === 0 : colours[index] === ground) continue;
      const [x, y] = [(index % width) + 0.5, Math.floor(index / width) + 0.5];
      farthest = Math.max(farthest, Math.hypot(x - centre, y - centre));
      drawn += 1;
    }
    // Within the zone, give or take the half pixel of a pixel's centre; and the monogram is there.
    assert.ok(farthest <= share * width + 0.71, `${name}: ink at ${farthest.toFixed(1)} px, beyond ${(share * width).toFixed(1)} px`);
    assert.ok(drawn > 0.01 * width * width, name);
  }
});

test('every mark contrasts with each ground it is placed on, in the four palettes', () => {
  const measure = (found, ground, name) => {
    assert.ok(found.length > 0, name);
    for (const paint of found) {
      const ratio = contrastRatio(paint, ground);
      assert.ok(ratio >= GRAPHIC, `${name}: ${paint} on ${ground}: ${ratio.toFixed(2)}:1 < ${GRAPHIC}:1`);
    }
  };
  for (const [theme, scheme] of PALETTES) {
    const marks = ['schuss', 'monogram', 'monogram_small'].map((logo) => `logo/${logo}_${theme}_${scheme}.svg`);
    // The logo is drawn on the background of the app and on its cards.
    for (const ground of ['bg', 'card'].map((role) => colour(`${theme}.${scheme}.${role}`))) {
      for (const name of marks) measure(shapes(text(name)).map(outer), ground, `${theme} ${scheme}: ${name}`);
    }
    // The logo takes the colours of its palette: the text, and the accent inside the ring.
    for (const logo of ['monogram', 'monogram_small']) {
      assert.deepEqual(shapes(text(`logo/${logo}_${theme}_${scheme}.svg`)).map((shape) => [shape.tag, shape.fill, shape.stroke]), [
        ['path', 'none', colour(`${theme}.${scheme}.text`)],
        ['circle', colour(`${theme}.${scheme}.accent`), colour(`${theme}.${scheme}.text`)],
      ]);
    }
  }
  // An app icon carries its own ground, its first shape.
  for (const variant of ['light', 'dark', 'tinted']) {
    const [ground, ...rest] = shapes(icon(variant));
    assert.deepEqual([ground.tag, ground.stroke], ['rect', undefined], variant);
    measure(rest.map(outer), ground.fill, variant);
  }
});

test('the logo is the dotted S of Poudreuse, with Schuss in Archivo beside it, in one colour or in its palette', async () => {
  // design/directions.html, monogram() of Poudreuse: the trace in dots of 8.5 every 11.2, and the
  // ring of 8.5 where it starts.
  const trace = 'd="M73,17 C47,6 19,21 31,40 C40,54 67,47 73,63 C80,84 52,94 27,84" fill="none"';
  for (const name of ASSETS.map(([file]) => file).filter((file) => file.startsWith('logo/') && !file.includes('_small_'))) {
    const svg = text(name);
    assert.ok(svg.includes(' role="img" aria-label="Schuss">\n'), name);
    assert.ok(svg.includes(`<path ${trace} stroke="`) && svg.includes('stroke-width="8.5" stroke-linecap="round" stroke-dasharray="0 11.2"/>'), name);
    assert.match(svg, /<circle cx="73" cy="17" r="8.5" fill="[^"]+" stroke="[^"]+" stroke-width="2.5"\/>/, name);
    assert.equal(svg.match(/<path /g).length, name.includes('schuss_') ? 2 : 1, name);
  }
  for (const name of ['logo/schuss_mono.svg', 'logo/monogram_mono.svg']) {
    assert.deepEqual([...new Set(text(name).match(/(?:fill|stroke)="[^"n][^"]*"/g))], ['stroke="currentColor"', 'fill="currentColor"'], name);
  }
  // The full logo, as on the board: the monogram in a box of 100, a gap of 22/112 of it, and
  // Schuss at 84/112 of it (75), its capitals (686/1000 em in Archivo) centred on the monogram:
  // from 50 - 75 × 0.686 / 2 = 24.3 to 75.7, which the h and the round letters pass a little.
  const svg = text('logo/schuss_givre_light.svg');
  const [, width] = /viewBox="0 0 ([\d.]+) 100"/.exec(svg);
  // The word, about 3.9 times as wide as its capitals are tall, ends before 360: checked before
  // the logo is drawn, so that a logo far too wide fails at once.
  assert.ok(width > 119.6 && width < 360, width);
  // The word is closed outlines only, one per letter: each starts at M, goes by lines and
  // quadratic curves and closes at Z, and ends before the next begins.
  const word = shapes(svg).at(-1).d;
  assert.match(word, /^(M[-\d. LQ]+Z)+$/);
  const xs = word.split('M').slice(1).map((letter) => letter.match(/[-\d.]+/g).map(Number).filter((_, at) => at % 2 === 0));
  assert.equal(xs.length, 6);
  for (let at = 1; at < 6; at += 1) assert.ok(Math.max(...xs[at - 1]) < Math.min(...xs[at]), `letter ${at + 1} runs into the one before`);
  // In Archivo at 800/75 (gvar and HVAR, read from the TrueType inside its WOFF2), the S begins
  // 32/1000 em into its advance, the five letters before the last s advance 2438.67/1000 em, less
  // 5 trackings of 5/1000, and that s ends 420/1000 into its own: the word is 75 × 2.80167 wide.
  const [start, end] = [Math.min(...xs.flat()), Math.max(...xs.flat())];
  assert.ok(Math.abs(end - start - 210.13) < 0.05, `${start} ${end}`);
  const scale = 2;
  const drawn = await ink(svg, Math.round(width * scale));
  const columns = Math.round(width * scale);
  const rows = (from, to) => {
    const found = new Set();
    drawn.forEach((on, index) => {
      const x = (index % columns) / scale;
      if (on && x >= from && x < to) found.add(Math.floor(index / columns) / scale);
    });
    return [Math.min(...found), Math.max(...found)];
  };
  // Nothing in the gap, then the word from x = 119.6. In the font file, its advances add up to
  // 2885/1000 em at width 75 and weight 800, and to 3463/1000 at width 100 and weight 600: about
  // 3.9 times as wide as tall, against 4.7.
  assert.deepEqual(rows(83, 119.5), [Infinity, -Infinity]);
  const [top, bottom] = rows(119.5, Number(width));
  assert.ok(top > 20 && top <= 24.3 && bottom >= 75.7 && bottom < 78, `${top} ${bottom}`);
  const ratio = (end - start) / (bottom - top);
  assert.ok(ratio > 3.5 && ratio < 4.3, `${ratio}`);
  // The frame leaves as much room right of the word as left of the monogram, its dots included,
  // to the pixel at 4 px a unit, the quarter of a unit to which the build measures it: there, as
  // many columns lie between the edge and the first touched by any ink on the left, as between
  // the last one and the edge on the right.
  const fine = await rasterize(svg, Math.round(width * 4));
  let [first, last] = [Infinity, -Infinity];
  for (let index = 0; index < fine.width * fine.height; index += 1) {
    if (fine.data[index * 4 + 3] > 0) [first, last] = [Math.min(first, index % fine.width), Math.max(last, index % fine.width)];
  }
  assert.equal(fine.width, width * 4);
  assert.ok(first / 4 > 20, `${first}`);
  assert.equal(fine.width - 1 - last, first);
});

test('the word is drawn in Archivo at weight 800 and width 75: its outlines as well as its advances', async () => {
  // fontkit varies the advances of a WOFF2 (HVAR) but not its outlines (gvar), so the S must be
  // measured in both. In the font file, the S spans 52 to 619/1000 em and advances 672.5 at weight
  // 400 and width 100, and spans 32 to 512 and advances 537 at weight 800 and width 75.
  const measure = async (axes) => {
    const S = (await archivo(axes)).glyphForCodePoint(0x53);
    return [S.path.bbox.minX, S.path.bbox.maxX, Math.round(S.advanceWidth * 10) / 10];
  };
  assert.deepEqual(await measure({ wght: 400, wdth: 100 }), [52, 619, 672.5]);
  assert.deepEqual(await measure({ wght: 800, wdth: 75 }), [32, 512, 537]);
});

test('everything a logo or an icon draws lies inside its frame, half of each stroke included', () => {
  // A path by its points and control points (a Bézier curve stays inside them), a circle by its
  // radius, a rect by its sides; in a group, through its translate and its scale.
  const svgs = [...[...FILES].filter(([name]) => /^(logo|icons)\/.+\.svg$/.test(name)).map(([name]) => [name, text(name)]), ...[...PICTURES].map(([name, { svg }]) => [name, svg])];
  // 15 logos and the favicon, then the SVG of each of the 18 PNG icons.
  assert.equal(svgs.length, 16 + 18);
  for (const [name, svg] of svgs) {
    const [, width, height] = /^<svg [^>]*viewBox="0 0 ([\d.]+) ([\d.]+)"/.exec(svg).map(Number);
    let [dx, dy, k] = [0, 0, 1];
    const box = [Infinity, Infinity, -Infinity, -Infinity];
    for (const [, close, tag, body] of svg.matchAll(/<(\/?)(g|path|circle|rect)\b([^>]*)>/g)) {
      const at = Object.fromEntries([...body.matchAll(/([a-z-]+)="([^"]*)"/g)].map(([, key, value]) => [key, value]));
      if (tag === 'g') {
        [dx, dy, k] = close ? [0, 0, 1] : /^translate\(([\d.]+) ([\d.]+)\) scale\(([\d.]+)\)$/.exec(at.transform).slice(1).map(Number);
        continue;
      }
      const pad = at.stroke === undefined || at.stroke === 'none' ? 0 : Number(at['stroke-width']) / 2;
      const r = Number(at.r ?? 0);
      const points = { path: () => at.d.match(/[-\d.]+/g).map(Number), circle: () => [at.cx - r, at.cy - r, +at.cx + r, +at.cy + r], rect: () => [+(at.x ?? 0), +(at.y ?? 0), +(at.x ?? 0) + +at.width, +(at.y ?? 0) + +at.height] }[tag]();
      if (tag === 'path') assert.match(at.d, /^[MLQCZ\d., -]+$/, name);
      for (let index = 0; index < points.length; index += 2) {
        const [x, y] = [points[index], points[index + 1]];
        box.splice(0, 4, Math.min(box[0], dx + k * (x - pad)), Math.min(box[1], dy + k * (y - pad)), Math.max(box[2], dx + k * (x + pad)), Math.max(box[3], dy + k * (y + pad)));
      }
    }
    assert.ok(box[0] >= 0 && box[1] >= 0 && box[2] <= width && box[3] <= height, `${name}: ${box.map((value) => value.toFixed(2))} in ${width} × ${height}`);
  }
});

test('for 32 px and less, the monogram is small: its beads touch and each line is a pixel wide at 16 px', async () => {
  // The same trace, in beads of 12 every 11.2 that make one line, and a ring of 6.5 around 10.5:
  // at 16 px, 1.92 and 1.04 px. The dots of the whole monogram, 8.5 apart by 2.7, blur there.
  const trace = 'd="M73,17 C47,6 19,21 31,40 C40,54 67,47 73,63 C80,84 52,94 27,84" fill="none"';
  for (const name of ASSETS.map(([file]) => file).filter((file) => file.startsWith('logo/monogram_small_'))) {
    const svg = text(name);
    assert.ok(svg.includes(' role="img" aria-label="Schuss">\n'), name);
    assert.ok(svg.includes(`<path ${trace} stroke="`) && svg.includes('stroke-width="12" stroke-linecap="round" stroke-dasharray="0 11.2"/>'), name);
    assert.match(svg, /<circle cx="73" cy="17" r="10.5" fill="[^"]+" stroke="[^"]+" stroke-width="6.5"\/>/, name);
  }
  // Drawn at 16 px, the small monogram is one piece of ink; the whole one falls apart.
  const mono = (name) => text(name).replaceAll('currentColor', '#000000');
  assert.equal(pieces(await ink(mono('logo/monogram_small_mono.svg'), 16), 16), 1);
  assert.ok(pieces(await ink(mono('logo/monogram_mono.svg'), 16), 16) > 1);
  // The favicon is small: favicon.svg, and the images of 16 and 32 px of favicon.ico; that of
  // 48 px is the whole icon of the web app.
  const favicon = text('icons/web/favicon.svg');
  assert.ok(favicon.includes('stroke-width="12" stroke-linecap="round" stroke-dasharray="0 11.2"/>'));
  const bytes = Buffer.from(FILES.get('icons/web/favicon.ico'));
  for (const [index, side] of [16, 32, 48].entries()) {
    const entry = 6 + 16 * index;
    const image = decode(bytes.subarray(bytes.readUInt32LE(entry + 12), bytes.readUInt32LE(entry + 12) + bytes.readUInt32LE(entry + 8)));
    const drawn = await rasterize(favicon, side);
    assert.equal(Buffer.from(image.data).equals(Buffer.from(drawn.data)), side <= 32, `${side} px`);
  }
});

test('the review page shows every mark the build writes', () => {
  const page = readFileSync(new URL('../review.html', import.meta.url), 'utf8');
  const listed = page.match(/<script type="application\/json" id="files">\n([^<]*)<\/script>/);
  assert.notEqual(listed, null, 'review.html lists the files it shows');
  assert.deepEqual(JSON.parse(listed[1]).sort(), ASSETS.map(([name]) => name).sort());
});
