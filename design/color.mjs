// The colour maths of the contrast gate, ported from the checker of design/directions.html: the
// contrast ratio of WCAG 2, CIELAB, CIEDE2000, and the simulation of colour vision deficiency.

const hexToRgb = (hex) => [1, 3, 5].map((index) => parseInt(hex.slice(index, index + 2), 16) / 255);

// sRGB to linear light (IEC 61966-2-1).
// The disable below hides two mutants. `c < 0.04045` is equivalent: no 8-bit channel is 0.04045
// (10/255 is below, 11/255 above). `c > 0.04045` swaps the pieces and is killed by "the
// simulation works on linear light" (0x0A on the linear piece), the contrast tests and others,
// as checked by applying it by hand. Residual risk: none for 8-bit colours, the only input.
// Stryker disable next-line EqualityOperator: equivalent, see above
const toLinear = (c) => (c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4));

// Relative luminance and contrast ratio, as WCAG 2 defines them.
export function luminance(hex) {
  const [r, g, b] = hexToRgb(hex).map(toLinear);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrastRatio(a, b) {
  const [la, lb] = [luminance(a), luminance(b)];
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

// G. M. Machado, M. M. Oliveira, L. A. F. Fernandes (2009), "A Physiologically-based Model for
// Simulation of Color Vision Deficiency", IEEE TVCG 15(6): the matrices of severity 1.0
// (dichromacy), applied to linear sRGB.
const VISIONS = {
  normal: null,
  deuteranopia: [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.01182, 0.04294, 0.968881]],
  protanopia: [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
  tritanopia: [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.3039]],
};

// The colour `hex` as a person with `vision` sees it, in linear sRGB clamped to [0, 1].
export function simulate(hex, vision) {
  if (!Object.hasOwn(VISIONS, vision)) throw new Error(`unknown vision ${JSON.stringify(vision)}`);
  const linear = hexToRgb(hex).map(toLinear);
  const matrix = VISIONS[vision];
  if (matrix === null) return linear;
  return matrix.map((row) => Math.min(1, Math.max(0, row[0] * linear[0] + row[1] * linear[1] + row[2] * linear[2])));
}

// Linear sRGB to CIELAB, under D65.
export function lab([r, g, b]) {
  const x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047;
  const y = 0.2126729 * r + 0.7151522 * g + 0.072175 * b;
  const z = (0.0193339 * r + 0.119192 * g + 0.9503041 * b) / 1.08883;
  // The disable below hides two mutants. `t >= 216 / 24389` is equivalent: both pieces of f give
  // 6/29 there. `t <= 216 / 24389` swaps the pieces and is killed by "lab converts linear sRGB to
  // CIELAB D65", as checked by applying it by hand. Residual risk: at t = 216/24389 exactly, the
  // two pieces may differ in the last bit of a double, far below the 4 decimals of any test.
  // Stryker disable next-line EqualityOperator: equivalent, see above
  const f = (t) => (t > 216 / 24389 ? Math.cbrt(t) : ((24389 / 27) * t + 16) / 116);
  const [fx, fy, fz] = [f(x), f(y), f(z)];
  return [116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)];
}

// An angle in degrees, brought into [0, 360).
const turn = (deg) => deg - 360 * Math.floor(deg / 360);

// CIEDE2000, after G. Sharma, W. Wu, E. N. Dalal (2005), with kL = kC = kH = 1. Their special
// case for a zero chroma is left out: dHp is then zero, and the hues reach the distance only
// through it (in dHp / SH and in the RT term), so the case changes no result.
export function ciede2000([L1, a1, b1], [L2, a2, b2]) {
  const rad = Math.PI / 180;
  const C1 = Math.hypot(a1, b1);
  const C2 = Math.hypot(a2, b2);
  const Cb7 = Math.pow((C1 + C2) / 2, 7);
  const G = 0.5 * (1 - Math.sqrt(Cb7 / (Cb7 + Math.pow(25, 7))));
  const a1p = (1 + G) * a1;
  const a2p = (1 + G) * a2;
  const C1p = Math.hypot(a1p, b1);
  const C2p = Math.hypot(a2p, b2);
  const h1p = turn(Math.atan2(b1, a1p) / rad);
  const h2p = turn(Math.atan2(b2, a2p) / rad);
  // The hue difference along the shorter arc, in [-180, 180]. dhp reaches the distance only
  // through sin(dhp / 2) and turn(h1p + dhp / 2), which a change of 720° leaves as they are.
  let dhp = h2p - h1p;
  // The two disables below hide one mutant each, the other sign of 360: equivalent, the two values
  // are 720° apart, a full turn of dhp / 2. Residual risk: turn() of a larger sum may differ in
  // the last bit of a double, far below the 4 decimals of Sharma's table.
  // Stryker disable next-line AssignmentOperator: equivalent, dhp - 360 and dhp + 360 are 720° apart
  if (dhp > 180) dhp -= 360;
  // Stryker disable next-line AssignmentOperator: equivalent, dhp + 360 and dhp - 360 are 720° apart
  if (dhp < -180) dhp += 360;
  const dLp = L2 - L1;
  const dCp = C2p - C1p;
  const dHp = 2 * Math.sqrt(C1p * C2p) * Math.sin((dhp / 2) * rad);
  const Lbp = (L1 + L2) / 2;
  const Cbp = (C1p + C2p) / 2;
  const Cbp7 = Math.pow(Cbp, 7);
  // The mean hue, halfway along the shorter arc: Sharma's (h1p + h2p ± 360) / 2.
  const hbp = turn(h1p + dhp / 2);
  const T =
    1 -
    0.17 * Math.cos((hbp - 30) * rad) +
    0.24 * Math.cos(2 * hbp * rad) +
    0.32 * Math.cos((3 * hbp + 6) * rad) -
    0.2 * Math.cos((4 * hbp - 63) * rad);
  const dTheta = 30 * Math.exp(-Math.pow((hbp - 275) / 25, 2));
  const RC = 2 * Math.sqrt(Cbp7 / (Cbp7 + Math.pow(25, 7)));
  const SL = 1 + (0.015 * Math.pow(Lbp - 50, 2)) / Math.sqrt(20 + Math.pow(Lbp - 50, 2));
  const SC = 1 + 0.045 * Cbp;
  const SH = 1 + 0.015 * Cbp * T;
  const RT = -Math.sin(2 * dTheta * rad) * RC;
  return Math.sqrt((dLp / SL) ** 2 + (dCp / SC) ** 2 + (dHp / SH) ** 2 + RT * (dCp / SC) * (dHp / SH));
}

// The CIEDE2000 distance of `a` from `b` as a person with `vision` sees them.
export const deltaE = (a, b, vision) => ciede2000(lab(simulate(a, vision)), lab(simulate(b, vision)));
