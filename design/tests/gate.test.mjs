// The contrast gate on the tokens of the identity: every pair of checks.json, in each of the four
// palettes, at its level, and the distance of the accent from each run colour.
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

import * as build from '../build.mjs';
import { contrastRatio } from '../color.mjs';
import { failures, gate, resolve } from '../gate.mjs';

const read = (name) => JSON.parse(readFileSync(new URL(`../${name}`, import.meta.url), 'utf8'));
const TOKENS = read('tokens.json');
const CHECKS = read('checks.json');
const PALETTES = ['givre light', 'givre dark', 'poudreuse light', 'poudreuse dark'];

// The tokens with `path` set to `value`.
function withToken(path, value) {
  const tokens = structuredClone(TOKENS);
  path.split('.').reduce((group, key) => group[key], tokens).$value = value;
  return tokens;
}

test('the decided palettes pass the gate: 42 contrasts and 25 distances in light, 46 and 29 in dark', () => {
  const results = gate(TOKENS, CHECKS);
  assert.deepEqual(failures(results), []);
  // In dark, the accent is also measured against the casing of the black run, in four visions,
  // and the accent of the dark app icon against its black. The levels of the runs add 9 pairs in
  // light (green, blue and red on the background and the cards, the black, the yellow of the
  // freeride on its outline) and 12 in dark (the casing of the black for the black, the yellow
  // on the map base too). The distances add the accent against the yellow, in four visions, and
  // the orange of the SOS against each level colour, in normal vision: 4 + 5.
  for (const palette of PALETTES) {
    const own = results.filter((result) => result.palette === palette);
    assert.equal(own.filter((result) => result.vision === undefined).length, palette.endsWith('dark') ? 34 + 12 : 33 + 9, palette);
    assert.equal(own.filter((result) => result.vision !== undefined).length, palette.endsWith('dark') ? 20 + 9 : 16 + 9, palette);
  }
  assert.equal(results.length, 2 * (42 + 25) + 2 * (46 + 29));
  assert.equal(results.length, 284);
  assert.ok(results.every((result) => result.pass && result.value >= result.required));
});

test('a pair takes the colours of its palette, its level, and its schemes only', () => {
  const results = gate(TOKENS, CHECKS);
  const find = (palette, pair, vision) =>
    results
      .filter((result) => result.palette === palette && result.pair === pair && result.vision === vision)
      .map((result) => ({ ...result, value: result.value.toFixed(2) }));
  // White on black: 21:1 whatever the level.
  assert.deepEqual(find('givre light', 'pill text / pill'), [
    { palette: 'givre light', pair: 'pill text / pill', value: '21.00', required: 4.5, level: 'AA', pass: true },
  ]);
  assert.deepEqual(find('poudreuse dark', 'banner distance / banner').map((result) => [result.value, result.required]), [['21.00', 7]]);
  assert.deepEqual(find('poudreuse dark', 'accent / red run', 'tritanopia').map((result) => Object.keys(result)), [
    ['palette', 'pair', 'vision', 'value', 'required', 'pass'],
  ]);
  assert.deepEqual(find('givre light', 'green run / lit relief').map((result) => result.required), [3]);
  // The text on the accent of each theme, read from tokens.json: the two themes differ.
  const own = (theme) => {
    const { onAccent, accent } = TOKENS.color[theme].light;
    return contrastRatio(onAccent.$value, accent.$value).toFixed(2);
  };
  assert.notEqual(own('givre'), own('poudreuse'));
  for (const theme of ['givre', 'poudreuse']) {
    assert.deepEqual(find(`${theme} light`, 'accent text / accent').map((result) => result.value), [own(theme)]);
  }
  assert.equal(find('givre dark', 'black run / map base').length, 0);
  assert.equal(find('givre light', 'black run / its casing').length, 0);
  assert.equal(find('poudreuse dark', 'black run / its casing').length, 1);
  assert.equal(find('givre dark', 'accent / red run', 'tritanopia').length, 1);
  assert.equal(find('givre light', 'accent / black run casing', 'normal').length, 0);
  assert.equal(find('poudreuse dark', 'accent / black run casing', 'deuteranopia').length, 1);
});

test('each palette is held to the levels of docs/identite.md: AAA for map names and key figures', () => {
  // docs/identite.md: "contrastes au moins WCAG AA partout, et AAA pour les noms sur la carte et
  // les chiffres clés"; the board adds 3:1 (WCAG 1.4.11) for a run line on the relief. In dark,
  // the black run is seen through its casing.
  assert.deepEqual(CHECKS.levels, { AA: 4.5, AAA: 7, graphic: 3 });
  const AAA = [
    'banner distance / banner',
    'key figures / bg',
    'key figures / card',
    'map label / map base',
    'map label / shaded relief',
    'map label / lit relief',
    'map label / halo',
    'altitude / map base',
    'altitude / shaded relief',
    'altitude / lit relief',
  ];
  // The dark app icon and the levels of the runs are graphics (WCAG 1.4.11).
  const counts = { light: { AA: 15, AAA: 10, graphic: 8 + 9 }, dark: { AA: 16, AAA: 10, graphic: 7 + 1 + 12 } };
  const results = gate(TOKENS, CHECKS);
  for (const palette of PALETTES) {
    const own = results.filter((result) => result.palette === palette && result.vision === undefined);
    const count = (level) => own.filter((result) => result.level === level).length;
    const scheme = palette.split(' ')[1];
    assert.deepEqual({ AA: count('AA'), AAA: count('AAA'), graphic: count('graphic') }, counts[scheme], palette);
    assert.deepEqual(own.filter((result) => result.level === 'AAA').map((result) => result.pair), AAA, palette);
  }
  // The accent stays apart from every run colour, for a colour-blind skier too.
  assert.deepEqual([CHECKS.deltaE.min, CHECKS.deltaE.visions], [20, ['normal', 'deuteranopia', 'protanopia', 'tritanopia']]);
});

test('a pair names the colours of the palette it is measured in, never a given theme or scheme', () => {
  const shape = /^\{color\.(\$theme\.\$scheme|run\.\$scheme|sos\.\$scheme|banner)\.[A-Za-z0-9]+\}$/;
  const references = [
    ...CHECKS.contrast.flatMap(({ fg, bg }) => [fg, bg]),
    ...CHECKS.deltaE.pairs.flatMap(({ a, b }) => [a, b]),
  ];
  assert.ok(references.length >= 80, references.length);
  for (const reference of references) assert.match(reference, shape);
});

test('the gate, the build and tokens.json know the same themes and schemes', () => {
  const { THEMES, SCHEMES, SHARED } = build;
  assert.deepEqual([CHECKS.themes, CHECKS.schemes], [THEMES, SCHEMES]);
  const groups = (group) => Object.keys(group).filter((key) => !key.startsWith('$'));
  assert.deepEqual(groups(TOKENS.color), [...THEMES, ...SHARED]);
  for (const theme of THEMES) assert.deepEqual(groups(TOKENS.color[theme]), SCHEMES, theme);
});

test('a distance pair with schemes or visions is measured in those only, against its own floor if it has one', () => {
  const pairs = [
    { pair: 'accent / black run casing', a: '{color.$theme.$scheme.accent}', b: '{color.run.$scheme.casingBlack}', schemes: ['dark'] },
    { pair: 'accent / green run', a: '{color.$theme.$scheme.accent}', b: '{color.run.$scheme.green}' },
    { pair: 'sos / green level', a: '{color.sos.$scheme.bg}', b: '{color.run.$scheme.green}', visions: ['normal'], min: 15 },
  ];
  // Checks without exceptions measure every pair at its own floor, or at the common one.
  const { exceptions, ...deltaE } = CHECKS.deltaE;
  assert.equal(exceptions.length, 1);
  const results = gate(TOKENS, { ...CHECKS, contrast: [], deltaE: { ...deltaE, pairs } });
  const measured = (pair) => [...new Set(results.filter((result) => result.pair === pair).map((result) => result.palette))];
  assert.deepEqual(measured('accent / black run casing'), ['givre dark', 'poudreuse dark']);
  assert.deepEqual(measured('accent / green run'), PALETTES);
  assert.deepEqual(measured('sos / green level'), PALETTES);
  assert.deepEqual([...new Set(results.filter((result) => result.pair === 'sos / green level').map((result) => `${result.vision} ${result.required}`))], ['normal 15']);
  assert.deepEqual([...new Set(results.filter((result) => result.pair === 'accent / green run').map((result) => result.required))], [20]);
  assert.equal(results.length, 6 * 4 + 4);
});

test('the orange of the SOS stays apart from every level colour, 15 in normal vision: a guard, not the rule of the accent', () => {
  // Decision 0019: the SOS orange is never on the map, so its pairs with the run levels have their
  // own floor, in normal vision only; no other pair has one. The closest, the dark red, is at 19.99.
  const own = CHECKS.deltaE.pairs.filter((pair) => pair.min !== undefined || pair.visions !== undefined);
  assert.deepEqual(
    own.map(({ pair, a, b, min, visions }) => [pair, a, b, min, visions]),
    ['green', 'blue', 'red', 'black', 'freeride'].map((level) => [`sos / ${level} level`, '{color.sos.$scheme.bg}', `{color.run.$scheme.${level}}`, 15, ['normal']]),
  );
  // The dark orange moved towards the dark red, 8.5 from it, fails.
  const found = failures(gate(withToken('color.sos.dark.bg', '#F05A3A'), CHECKS)).filter((line) => line.includes('sos / red level'));
  assert.deepEqual(found.map((line) => line.replace(/ΔE00 \d+\.\d\d/, 'ΔE00 x')), ['givre dark: sos / red level (normal): ΔE00 x < 15', 'poudreuse dark: sos / red level (normal): ΔE00 x < 15']);
});

// The file a path of the repository names, found upwards: Stryker runs the tests from a copy of
// design/ in its sandbox.
function upwards(path, dir = new URL('../', import.meta.url)) {
  if (existsSync(new URL(path, dir))) return true;
  const up = new URL('../', dir);
  return up.href !== dir.href && upwards(path, up);
}

test('the one exception is the accent of Poudreuse against the freeride yellow in tritanopia, at 15, with its reason and its decision', () => {
  // Decision 0019: the yellow is kept. In tritanopia, the lavender of Poudreuse comes within 16 to
  // 19 of it; 20 still holds in the three other visions, and in Givre.
  const [exception, ...others] = CHECKS.deltaE.exceptions;
  assert.deepEqual(others, []);
  const { reason, ...rest } = exception;
  assert.deepEqual(rest, { pair: 'accent / freeride level', themes: ['poudreuse'], visions: ['tritanopia'], min: 15, decision: 'docs/decisions/0019-jaune-du-freeride.md' });
  assert.ok(reason.length >= 40, reason);
  assert.ok(upwards(exception.decision), exception.decision);
  const results = gate(TOKENS, CHECKS);
  const required = (palette, vision, pair = 'accent / freeride level') =>
    results.filter((result) => result.palette === palette && result.pair === pair && result.vision === vision).map((result) => result.required);
  assert.deepEqual(required('poudreuse light', 'tritanopia'), [15]);
  assert.deepEqual(required('poudreuse dark', 'tritanopia'), [15]);
  assert.deepEqual(required('poudreuse dark', 'deuteranopia'), [20]);
  assert.deepEqual(required('givre dark', 'tritanopia'), [20]);
  // It keeps to its pair: the accent of Poudreuse against the red is still held to 20.
  assert.deepEqual(required('poudreuse dark', 'tritanopia', 'accent / red run'), [20]);
});

test('a pair under the floor of its exception still fails, named with its value', () => {
  // A paler dark yellow comes within 13.8 of the dark accent of Poudreuse in tritanopia.
  const found = failures(gate(withToken('color.run.dark.freeride', '#FFE14D'), CHECKS));
  assert.deepEqual(
    found.filter((line) => line.includes('freeride')).map((line) => line.replace(/ΔE00 \d+\.\d\d/, 'ΔE00 x')),
    ['poudreuse dark: accent / freeride level (tritanopia): ΔE00 x < 15'],
  );
  assert.ok(Number(found.find((line) => line.includes('freeride')).match(/ΔE00 (\d+\.\d\d)/)[1]) < 15);
});

test('an exception without its reason or its decision, or for no pair, fails the gate, named', () => {
  const [exception] = CHECKS.deltaE.exceptions;
  const withException = (changed) => ({ ...CHECKS, deltaE: { ...CHECKS.deltaE, exceptions: [changed] } });
  const { reason, decision, ...bare } = exception;
  const message = 'accent / freeride level: an exception needs a reason and the path of its decision';
  for (const changed of [{ ...bare, decision }, { ...bare, reason }, { ...bare, reason: '', decision }, { ...bare, reason, decision: '' }]) {
    assert.throws(() => gate(TOKENS, withException(changed)), { message }, JSON.stringify(changed));
  }
  assert.throws(() => gate(TOKENS, withException({ ...exception, pair: 'accent / nope' })), { message: 'accent / nope: an exception for no pair' });
});

test('an accent equal to a run colour fails, named with its palette and its value', () => {
  const tokens = withToken('color.givre.dark.accent', '{color.run.dark.blue}');
  const found = failures(gate(tokens, CHECKS));
  assert.deepEqual(
    found.filter((line) => line.includes('accent / blue run')),
    ['normal', 'deuteranopia', 'protanopia', 'tritanopia'].map(
      (vision) => `givre dark: accent / blue run (${vision}): ΔE00 0.00 < 20`,
    ),
  );
  assert.ok(found.every((line) => line.startsWith('givre dark: ')), found.join('\n'));
});

test('a text equal to its background fails, named with its palette and its value', () => {
  const tokens = withToken('color.poudreuse.light.text', '#EFEFF4');
  const found = failures(gate(tokens, CHECKS));
  assert.deepEqual(found.filter((line) => line.includes(' / bg:')), [
    'poudreuse light: text / bg: contrast 1.00:1 < 4.5:1 (AA)',
    'poudreuse light: key figures / bg: contrast 1.00:1 < 7:1 (AAA)',
  ]);
  assert.ok(found.every((line) => line.startsWith('poudreuse light: ')), found.join('\n'));
});

test('a pair exactly at its level passes, and just below it fails', () => {
  const checks = (level, min) => ({
    ...CHECKS,
    levels: { exact: level },
    contrast: [{ pair: 'text / itself', fg: '{color.$theme.$scheme.text}', bg: '{color.$theme.$scheme.text}', level: 'exact' }],
    deltaE: { ...CHECKS.deltaE, min, pairs: [{ pair: 'accent / itself', a: '{color.$theme.$scheme.accent}', b: '{color.$theme.$scheme.accent}' }], exceptions: [] },
  });
  assert.deepEqual(failures(gate(TOKENS, checks(1, 0))), []);
  const found = failures(gate(TOKENS, checks(1.001, 0.001)));
  assert.equal(found.length, 4 * 5);
  assert.equal(found[0], 'givre light: text / itself: contrast 1.00:1 < 1.001:1 (exact)');
  assert.equal(found[1], 'givre light: accent / itself (normal): ΔE00 0.00 < 0.001');
});

test('resolve follows aliases to a colour, and refuses a reference to anything else', () => {
  assert.equal(resolve(TOKENS, '{color.run.light.casingBlack}'), '#FFFFFF');
  assert.equal(resolve(TOKENS, '{color.givre.light.accent}'), '#00D2BA');
  const refused = [
    ['{color.givre.light.nope}', 'no token color.givre.light.nope'],
    ['{color.givre.light}', 'no token color.givre.light'],
    ['{color.toString}', 'no token color.toString'],
    ['color.givre.light.bg', 'not a reference: color.givre.light.bg'],
    ['{color.givre.light.bg', 'not a reference: {color.givre.light.bg'],
    ['x{color.givre.light.bg}', 'not a reference: x{color.givre.light.bg}'],
    ['{color.givre.light.bg}x', 'not a reference: {color.givre.light.bg}x'],
    ['{font.text}', 'font.text is not a colour: ["Archivo","system-ui","sans-serif"]'],
    ['{touchTarget}', 'touchTarget is not a colour: {"value":56,"unit":"px"}'],
  ];
  for (const [ref, message] of refused) assert.throws(() => resolve(TOKENS, ref), { message }, ref);
  const broken = withToken('color.sos.dark.text', '{color.sos.nope}');
  assert.throws(() => resolve(broken, '{color.sos.dark.text}'), { message: 'no token color.sos.nope' });
  for (const value of ['#00000', '#0000000', ' #000000']) {
    assert.throws(() => resolve(withToken('color.sos.dark.text', value), '{color.sos.dark.text}'), {
      message: `color.sos.dark.text is not a colour: ${JSON.stringify(value)}`,
    });
  }
  assert.throws(() => resolve({ color: null }, '{color.bg}'), { message: 'no token color.bg' });
});

test('a pair that names a missing token or level fails the gate, with the pair and the palette', () => {
  const missing = { ...CHECKS, contrast: [{ pair: 'text / nope', fg: '{color.$theme.$scheme.text}', bg: '{color.$theme.$scheme.nope}', level: 'AA' }] };
  assert.throws(() => gate(TOKENS, missing), { message: 'givre light: text / nope: no token color.givre.light.nope' });
  const level = { ...CHECKS, contrast: [{ ...CHECKS.contrast[0], level: 'AAAA' }] };
  assert.throws(() => gate(TOKENS, level), { message: 'givre light: text / bg: no level AAAA' });
  const distance = { ...CHECKS, deltaE: { ...CHECKS.deltaE, pairs: [{ pair: 'accent / nope', a: '{color.$theme.$scheme.accent}', b: '{color.run.$scheme.nope}' }], exceptions: [] } };
  assert.throws(() => gate(TOKENS, distance), { message: 'givre light: accent / nope: no token color.run.light.nope' });
});
