// The review page: its title, the pictograms it takes from design/dist/pictograms, and the legend
// it writes under each map.

import assert from 'node:assert/strict';
import { test } from 'node:test';

import { images, legendMarkup, review } from '../review.mjs';

const RUN = (fill) => `<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">\n<circle cx="12" cy="12" r="8.6" fill="${fill}"/>\n</svg>\n`;
const PLACE = '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">\n<path d="M4 3v5" stroke="currentColor"/>\n</svg>\n';
const FILES = {
  'run_green_light.svg': RUN('#17703A'),
  'run_green_dark.svg': RUN('#199540'),
  'place_bar.svg': PLACE,
  'lift_t_bar.svg': RUN('#000000'),
};
// Each image at 16 pixels of the map, 3 pixels of the image to one of the map.
const sized = (svg) => svg.replace('width="24" height="24"', 'width="48" height="48"');

test('a map takes the pictograms of its scheme under their names without it, and the others as they are', () => {
  assert.deepEqual(images(FILES, 'light', '#123456'), {
    run_green: sized(RUN('#17703A')),
    place_bar: sized(PLACE).replaceAll('currentColor', '#123456'),
    lift_t_bar: sized(RUN('#000000')),
  });
  assert.deepEqual(Object.keys(images(FILES, 'dark', '#123456')), ['run_green', 'place_bar', 'lift_t_bar']);
  assert.equal(images(FILES, 'dark', '#123456').run_green, sized(RUN('#199540')));
});

test('a pictogram keeps its drawing: only its size and the ink of a one-colour drawing change', () => {
  const drawing = '<svg width="24" height="24" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24" fill="#FFFFFF"/></svg>';
  // The attributes of the root alone take the size, in whatever order, and nothing inside it.
  assert.deepEqual(images({ 'place_peak.svg': drawing }, 'light', '#123456'), {
    place_peak: '<svg width="48" height="48" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24" fill="#FFFFFF"/></svg>',
  });
  // Neither a file of no scheme that ends like one, nor a file that is not a drawing, nor nothing.
  assert.deepEqual(Object.keys(images({ 'run_green_light.svg': RUN('#17703A'), 'run_green_dark.svg': RUN('#199540'), 'README.md': '# x', 'place_bar.png': 'x' }, 'light', '#000000')), ['run_green']);
  assert.deepEqual(images({}, 'light', '#000000'), {});
  // A scheme inside a name, not at its end, is no scheme: the drawing is for both.
  for (const scheme of ['light', 'dark']) assert.deepEqual(Object.keys(images({ 'place_dark_hut.svg': RUN('#000000') }, scheme, '#000000')), ['place_dark_hut'], scheme);
});

test('a drawing without a size of its own fails, rather than show at a size nobody chose', () => {
  assert.throws(() => images({ 'place_bar.svg': '<svg viewBox="0 0 24 24"></svg>' }, 'light', '#000000'), { message: 'place_bar.svg: no width and height on its <svg>' });
  assert.throws(() => images({ 'place_bar.svg': '<svg width="24" viewBox="0 0 24 24"></svg>' }, 'light', '#000000'), { message: 'place_bar.svg: no width and height on its <svg>' });
  // Nor a file with no drawing in it.
  assert.throws(() => images({ 'place_bar.svg': '<path d="M0 0h24"/>' }, 'light', '#000000'), { message: 'place_bar.svg: no <svg>' });
});

const STYLE = {
  layers: [
    { id: 'background', type: 'background', paint: { 'background-color': '#e4eaee' } },
    { id: 'run-labels', type: 'symbol', paint: { 'text-color': '#14171a' } },
  ],
};
const ENTRIES = [
  { rating: 'green', difficulties: ['novice'], pictogram: 'run_green', colour: '#17703a', casing: '#ffffff', outline: 0, dashed: false },
  { rating: 'freeride', difficulties: ['freeride', '<b>'], pictogram: 'run_freeride', colour: '#14171a', casing: '#848b94', outline: 2, dashed: true },
  { rating: null, difficulties: [], pictogram: null, colour: '#5b6670', casing: '#ffffff', outline: 0, dashed: true },
];
const items = (markup) => [...markup.matchAll(/<li>(.*?)<\/li>/gs)].map(([, item]) => item);
const decoded = (item) => [...item.matchAll(/<img [^>]*src="data:image\/svg\+xml;base64,([^"]+)"/g)].map(([, data]) => Buffer.from(data, 'base64').toString('utf8'));

test('the legend gives each level its line, its pictogram from design/dist and its name, on the colours of the map', () => {
  const markup = legendMarkup(STYLE, ENTRIES, { run_green: 'GREEN', run_freeride: 'FREERIDE', run_red: 'RED' });
  assert.match(markup, /^<ul class="legend" style="background: #e4eaee; color: #14171a">/);
  // The list holds its items and nothing else.
  assert.match(markup, /^<ul [^>]*>(<li>.*?<\/li>){3}<\/ul>$/s);
  const [green, freeride, unknown] = items(markup);
  assert.equal(items(markup).length, 3);
  // Each line crosses its box from side to side, at mid-height, the colour over the casing.
  for (const item of items(markup)) {
    const [, width, height] = item.match(/^<svg width="(\d+)" height="(\d+)"/) ?? assert.fail(item);
    const lines = [...item.matchAll(/<line x1="([\d.]+)" y1="([\d.]+)" x2="([\d.]+)" y2="([\d.]+)"/g)].map((found) => found.slice(1).map(Number));
    assert.equal(lines.length, 2, item);
    for (const [x1, y1, x2, y2] of lines) {
      assert.deepEqual([y1, y2], [height / 2, height / 2], item);
      assert.ok(x1 > 0 && x1 < width / 4 && x2 > (width * 3) / 4 && x2 < width, item);
    }
  }
  // The line as the map draws it: the casing, then the colour, dashed for a dashed level only.
  assert.match(green, /<line [^>]*stroke="#ffffff" stroke-width="4\.5"\/><line [^>]*stroke="#17703a" stroke-width="2\.5"\/>/);
  assert.match(freeride, /<line [^>]*stroke="#848b94" stroke-width="4\.5"\/><line [^>]*stroke="#14171a" stroke-width="2\.5" stroke-dasharray="5 3\.75"\/>/);
  assert.doesNotMatch(green, /dasharray/);
  assert.deepEqual([decoded(green), decoded(freeride), decoded(unknown)], [['GREEN'], ['FREERIDE'], []]);
  assert.match(green, /<span>Verte \(novice\)<\/span>/);
  assert.match(freeride, /<span>Freeride \(freeride, &lt;b&gt;\)<\/span>/);
  assert.match(unknown, /<span>Difficulté inconnue<\/span>/);
});

test('the legend names every level in French, and leaves room for a pictogram design/dist does not have yet', () => {
  const names = { green: 'Verte', blue: 'Bleue', red: 'Rouge', black: 'Noire', doubleBlack: 'Double noire', freeride: 'Freeride', extreme: 'Extrême' };
  for (const [rating, label] of Object.entries(names)) {
    const [item] = items(legendMarkup(STYLE, [{ ...ENTRIES[0], rating, difficulties: [] }], {}));
    assert.match(item, new RegExp(`<span>${label}</span>$`), rating);
    // Without the file, an empty square of the same size: the names stay aligned.
    assert.deepEqual(decoded(item), [], rating);
    assert.match(item, /<span class="pictogram"><\/span>/, rating);
  }
});

test('the review page draws every pictogram of the legend, or the room left for it, in the same square', () => {
  const page = review({}, {}, { resort: { name: 'Val Cenis', bbox: [0, 0, 1, 1] } }, { bg: '#ffffff', text: '#000000' }, {}, {});
  const [, sheet] = page.match(/<style>\n(.*?)<\/style>/s) ?? assert.fail('no style');
  // The drawings are 48 pixels wide, the room left for a missing one none: the sheet sizes both.
  const [, width, height] = sheet.match(/^\.legend \.pictogram \{[^}]*\bwidth: (\d+)px;[^}]*\bheight: (\d+)px;[^}]*\}$/m) ?? assert.fail('no size for the pictograms of the legend');
  assert.equal(width, height);
  assert.ok(Number(width) >= 16 && Number(width) <= 32, width);
});

test('the review page is titled with the name of its resort, escaped', () => {
  const page = (name) => review({}, {}, { resort: { name, bbox: [0, 0, 1, 1] } }, { bg: '#ffffff', text: '#000000' }, {}, {});
  assert.match(page('Val Cenis'), /<title>Schuss : le style de carte sur Val Cenis<\/title>/);
  assert.match(page('Val Cenis'), /<h1>Val Cenis, dans les quatre palettes<\/h1>/);
  assert.doesNotMatch(page('Val Cenis'), /Pralouvet/);
  assert.match(page('<i>Pra & Lou</i>'), /<h1>&lt;i&gt;Pra &amp; Lou&lt;\/i&gt;, dans les quatre palettes<\/h1>/);
});
