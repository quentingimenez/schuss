// The contrast gate of the identity. In each palette, a theme in a scheme, it measures the WCAG
// contrast of each pair of checks.json against its level, and the CIEDE2000 distance of each
// distance pair under each vision. The pairs name tokens by reference: no colour is copied.
import { contrastRatio, deltaE } from './color.mjs';

const REFERENCE = /^\{([^{}]+)\}$/;
const HEX = /^#[0-9A-Fa-f]{6}$/;

const child = (group, key) => (typeof group === 'object' && group !== null && Object.hasOwn(group, key) ? group[key] : undefined);

// The colour that a reference such as {color.run.light.green} names in `tokens`, through aliases.
export function resolve(tokens, ref) {
  const match = REFERENCE.exec(ref);
  if (match === null) throw new Error(`not a reference: ${ref}`);
  const path = match[1];
  const value = child(path.split('.').reduce(child, tokens), '$value');
  if (value === undefined) throw new Error(`no token ${path}`);
  if (REFERENCE.test(value)) return resolve(tokens, value);
  if (!HEX.test(value)) throw new Error(`${path} is not a colour: ${JSON.stringify(value)}`);
  return value;
}

// Every measure of `checks` on `tokens`, each with the value it must reach. A pair with `schemes`
// is measured in those schemes only.
export function gate(tokens, checks) {
  const results = [];
  for (const theme of checks.themes) {
    for (const scheme of checks.schemes) {
      const palette = `${theme} ${scheme}`;
      const within = (schemes) => schemes === undefined || schemes.includes(scheme);
      const colour = (pair, ref) => {
        try {
          return resolve(tokens, ref.replaceAll('$theme', theme).replaceAll('$scheme', scheme));
        } catch (error) {
          throw new Error(`${palette}: ${pair}: ${error.message}`);
        }
      };
      for (const { pair, fg, bg, level, schemes } of checks.contrast) {
        if (!within(schemes)) continue;
        if (!Object.hasOwn(checks.levels, level)) throw new Error(`${palette}: ${pair}: no level ${level}`);
        const required = checks.levels[level];
        const value = contrastRatio(colour(pair, fg), colour(pair, bg));
        results.push({ palette, pair, value, required, level, pass: value >= required });
      }
      const { min, visions, pairs } = checks.deltaE;
      for (const vision of visions) {
        for (const { pair, a, b, schemes } of pairs) {
          if (!within(schemes)) continue;
          const value = deltaE(colour(pair, a), colour(pair, b), vision);
          results.push({ palette, pair, vision, value, required: min, pass: value >= min });
        }
      }
    }
  }
  return results;
}

// One line per measure that falls short, with its palette, its pair and its value.
export function failures(results) {
  return results
    .filter((result) => !result.pass)
    .map(({ palette, pair, vision, value, required, level }) =>
      vision === undefined
        ? `${palette}: ${pair}: contrast ${value.toFixed(2)}:1 < ${required}:1 (${level})`
        : `${palette}: ${pair} (${vision}): ΔE00 ${value.toFixed(2)} < ${required}`,
    );
}
