// The colour maths of the gate against published data: the CIEDE2000 test data of Sharma, Wu &
// Dalal (2005), the contrast ratio of WCAG 2, CIELAB (CIE 15) and the matrices of Machado,
// Oliveira & Fernandes (2009). The expected values come from those sources, not from color.mjs.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { ciede2000, contrastRatio, deltaE, lab, simulate } from '../color.mjs';

// "The CIEDE2000 Color-Difference Formula: Implementation Notes, Supplementary Test Data, and
// Mathematical Observations", Color Research & Application 30(1), 2005, table 1:
// L1 a1 b1 L2 a2 b2 ΔE00.
const SHARMA = `
50.0000 2.6772 -79.7751 50.0000 0.0000 -82.7485 2.0425
50.0000 3.1571 -77.2803 50.0000 0.0000 -82.7485 2.8615
50.0000 2.8361 -74.0200 50.0000 0.0000 -82.7485 3.4412
50.0000 -1.3802 -84.2814 50.0000 0.0000 -82.7485 1.0000
50.0000 -1.1848 -84.8006 50.0000 0.0000 -82.7485 1.0000
50.0000 -0.9009 -85.5211 50.0000 0.0000 -82.7485 1.0000
50.0000 0.0000 0.0000 50.0000 -1.0000 2.0000 2.3669
50.0000 -1.0000 2.0000 50.0000 0.0000 0.0000 2.3669
50.0000 2.4900 -0.0010 50.0000 -2.4900 0.0009 7.1792
50.0000 2.4900 -0.0010 50.0000 -2.4900 0.0010 7.1792
50.0000 2.4900 -0.0010 50.0000 -2.4900 0.0011 7.2195
50.0000 2.4900 -0.0010 50.0000 -2.4900 0.0012 7.2195
50.0000 -0.0010 2.4900 50.0000 0.0009 -2.4900 4.8045
50.0000 -0.0010 2.4900 50.0000 0.0010 -2.4900 4.8045
50.0000 -0.0010 2.4900 50.0000 0.0011 -2.4900 4.7461
50.0000 2.5000 0.0000 50.0000 0.0000 -2.5000 4.3065
50.0000 2.5000 0.0000 73.0000 25.0000 -18.0000 27.1492
50.0000 2.5000 0.0000 61.0000 -5.0000 29.0000 22.8977
50.0000 2.5000 0.0000 56.0000 -27.0000 -3.0000 31.9030
50.0000 2.5000 0.0000 58.0000 24.0000 15.0000 19.4535
50.0000 2.5000 0.0000 50.0000 3.1736 0.5854 1.0000
50.0000 2.5000 0.0000 50.0000 3.2972 0.0000 1.0000
50.0000 2.5000 0.0000 50.0000 1.8634 0.5757 1.0000
50.0000 2.5000 0.0000 50.0000 3.2592 0.3350 1.0000
60.2574 -34.0099 36.2677 60.4626 -34.1751 39.4387 1.2644
63.0109 -31.0961 -5.8663 62.8187 -29.7946 -4.0864 1.2630
61.2901 3.7196 -5.3901 61.4292 2.2480 -4.9620 1.8731
35.0831 -44.1164 3.7933 35.0232 -40.0716 1.5901 1.8645
22.7233 20.0904 -46.6940 23.0331 14.9730 -42.5619 2.0373
36.4612 47.8580 18.3852 36.2715 50.5065 21.2231 1.4146
90.8027 -2.0831 1.4410 91.1528 -1.6435 0.0447 1.4441
90.9257 -0.5406 -0.9208 88.6381 -0.8985 -0.7239 1.5381
6.7747 -0.2908 -2.4247 5.8714 -0.0985 -2.2286 0.6377
2.0776 0.0795 -1.1350 0.9033 -0.0636 -0.5514 0.9082`;

test('CIEDE2000 gives the 34 differences of Sharma, Wu & Dalal to 4 decimals, both ways', () => {
  const rows = SHARMA.trim().split('\n').map((line) => line.split(' ').map(Number));
  assert.equal(rows.length, 34);
  for (const [index, [L1, a1, b1, L2, a2, b2, expected]] of rows.entries()) {
    for (const found of [ciede2000([L1, a1, b1], [L2, a2, b2]), ciede2000([L2, a2, b2], [L1, a1, b1])]) {
      assert.equal(found.toFixed(4), expected.toFixed(4), `pair ${index + 1}`);
    }
  }
});

test('the contrast ratio is 21:1 for black on white and 1:1 for a colour on itself', () => {
  assert.equal(contrastRatio('#000000', '#FFFFFF').toFixed(10), '21.0000000000');
  assert.equal(contrastRatio('#FFFFFF', '#000000').toFixed(10), '21.0000000000');
  for (const hex of ['#000000', '#767676', '#00D2BA', '#FFFFFF']) {
    assert.equal(contrastRatio(hex, hex), 1, hex);
  }
});

test('the contrast ratio pins the greys on each side of AA on white', () => {
  // WCAG 2: L = 0.2126 R + 0.7152 G + 0.0722 B of linear sRGB, (L1 + 0.05) / (L2 + 0.05).
  // #767676 is the lightest grey that passes AA on white (4.54:1), #777777 fails it (4.48:1).
  assert.equal(contrastRatio('#767676', '#FFFFFF').toFixed(4), '4.5422');
  assert.equal(contrastRatio('#FFFFFF', '#777777').toFixed(4), '4.4781');
  // The channels count with their own weights: pure green against pure blue.
  assert.equal(contrastRatio('#00FF00', '#0000FF').toFixed(4), '6.2619');
});

// sRGB primaries in CIELAB (D65), as colour converters publish them to two decimals; black,
// white, and a grey dark enough for the linear segment of L* (L* = 24389/27 Y).
test('lab converts linear sRGB to CIELAB D65', () => {
  const cases = [
    [[1, 0, 0], [53.24, 80.09, 67.2]],
    [[0, 1, 0], [87.73, -86.18, 83.18]],
    [[0, 0, 1], [32.3, 79.19, -107.86]],
    [[1, 1, 1], [100, 0, 0]],
    [[0, 0, 0], [0, 0, 0]],
    [[0.001, 0.001, 0.001], [0.9033, 0, 0]],
  ];
  for (const [rgb, expected] of cases) {
    const found = lab(rgb);
    for (const [index, value] of expected.entries()) {
      assert.ok(Math.abs(found[index] - value) < 0.005, `${rgb}: ${found} instead of ${expected}`);
    }
  }
});

// Table 1 of Machado, Oliveira & Fernandes (2009), severity 1.0, applied to linear sRGB: each
// primary gives a column of the matrix, clamped to [0, 1].
const MACHADO = {
  protanopia: [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
  deuteranopia: [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.01182, 0.04294, 0.968881]],
  tritanopia: [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.3039]],
};
const clamp = (value) => Math.min(1, Math.max(0, value));
const close = (found, expected, message, tolerance = 1e-9) => {
  assert.equal(found.length, 3, message);
  for (const [index, value] of expected.entries()) {
    assert.ok(Math.abs(found[index] - value) < tolerance, `${message}: ${found} instead of ${expected}`);
  }
};

test('the simulation applies the matrix of Machado 2009 to each linear primary', () => {
  for (const [vision, matrix] of Object.entries(MACHADO)) {
    for (const [column, hex] of ['#FF0000', '#00FF00', '#0000FF'].entries()) {
      close(simulate(hex, vision), matrix.map((row) => clamp(row[column])), `${vision} ${hex}`);
    }
    // A primary clamps each negative coefficient to 0. Two primaries at 0x80 (0.2158605 in
    // linear light) show each one: some sum of two coefficients of its row lies in (0, 1).
    for (const [hex, a, b] of [['#808000', 0, 1], ['#800080', 0, 2], ['#008080', 1, 2]]) {
      const expected = matrix.map((row) => clamp(0.2158605 * (row[a] + row[b])));
      close(simulate(hex, vision), expected, `${vision} ${hex}`, 1e-7);
    }
  }
});

test('the simulation works on linear light, and keeps normal vision as it is', () => {
  // sRGB 0x80 is 0.2158605 in linear light, 0x0A is 0.0030353 on the linear segment of the
  // transfer function (IEC 61966-2-1).
  const half = 0.2158605;
  const protan = MACHADO.protanopia.map((row) => clamp(row[0] * half));
  close(simulate('#800000', 'protanopia'), protan, 'protanopia #800000', 1e-7);
  close(simulate('#800A00', 'normal'), [half, 0.0030353, 0], 'normal #800A00', 1e-7);
  // A sum of two primaries goes past 1 and is clamped.
  close(simulate('#FFFF00', 'protanopia'), [1, 0.900784, 0], 'protanopia #FFFF00');
});

test('a grey stays the same grey in every vision: each row of a matrix sums to 1', () => {
  for (const vision of ['normal', ...Object.keys(MACHADO)]) {
    for (const hex of ['#000000', '#3C3C3C', '#808080', '#FFFFFF']) {
      const [r, g, b] = simulate(hex, vision);
      const grey = simulate(hex, 'normal')[0];
      for (const channel of [r, g, b]) assert.ok(Math.abs(channel - grey) < 2e-6, `${vision} ${hex}`);
    }
  }
});

test('an unknown vision is refused', () => {
  for (const vision of ['achromatopsia', 'Normal', '', 'constructor']) {
    assert.throws(() => simulate('#00D2BA', vision), { message: `unknown vision ${JSON.stringify(vision)}` });
  }
});

test('deltaE compares the simulated colours: equal under one vision, apart under another', () => {
  assert.equal(deltaE('#00D2BA', '#00D2BA', 'tritanopia'), 0);
  // Under deuteranopia, red and green both fall on the yellow-blue axis.
  const normal = deltaE('#FF0000', '#00FF00', 'normal');
  const deutan = deltaE('#FF0000', '#00FF00', 'deuteranopia');
  assert.equal(normal.toFixed(4), ciede2000(lab([1, 0, 0]), lab([0, 1, 0])).toFixed(4));
  assert.ok(normal > 80 && deutan < normal / 2, `${normal} ${deutan}`);
});
