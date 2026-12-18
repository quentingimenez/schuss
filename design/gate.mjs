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

// A floor of ΔE00: a number of 0 or more. `value >= null` holds for every value, so a floor of
// null, as one under 0, would measure nothing.
function floor(value, where) {
  if (!Number.isFinite(value) || value < 0) throw new Error(`${where} must be a number of 0 or more, not ${JSON.stringify(value)}`);
  return value;
}

// Some of `known`, at least one, in a list.
const someOf = (list, known) => Array.isArray(list) && list.length > 0 && list.every((item) => known.includes(item));

// The floor of each distance pair, by its name, once each pair has a name of its own and a floor.
function floors(checks) {
  const { min, pairs } = checks.deltaE;
  floor(min, 'deltaE.min: a floor');
  const names = [...checks.contrast, ...pairs].map(({ pair }) => pair);
  const twice = names.find((name, index) => names.indexOf(name) !== index);
  if (twice !== undefined) throw new Error(`${twice}: two pairs of this name`);
  return new Map(pairs.map(({ pair, min: own = min }) => [pair, floor(own, `${pair}: its floor`)]));
}

// Each exception lowers the floor of one distance pair, in some of the themes and visions it is
// measured in, to a floor of its own above 0; it gives its reason and its decision. Any other is
// refused, named by its place in the list and its pair.
function checkExceptions(checks, floorOf) {
  const { visions, pairs, exceptions = [] } = checks.deltaE;
  exceptions.forEach(({ pair, themes, visions: only, min, reason, decision }, index) => {
    const refuse = (problem) => {
      throw new Error(`deltaE.exceptions[${index}] (${pair}): ${problem}`);
    };
    if (!reason || !decision) refuse('it needs a reason and the path of its decision');
    const measured = pairs.find((found) => found.pair === pair);
    if (measured === undefined) refuse('no distance pair has this name');
    if (!someOf(themes, checks.themes)) refuse(`its themes must be some of ${checks.themes.join(', ')}, not ${JSON.stringify(themes)}`);
    const seen = visions.filter((vision) => measured.visions === undefined || measured.visions.includes(vision));
    if (!someOf(only, seen)) refuse(`its visions must be some of those its pair is measured in (${seen.join(', ')}), not ${JSON.stringify(only)}`);
    const lowered = floorOf.get(pair);
    if (!(Number.isFinite(min) && min > 0 && min < lowered)) refuse(`its min must be a number above 0 and under ${lowered}, the floor it lowers, not ${JSON.stringify(min)}`);
  });
  return exceptions;
}

// Every measure of `checks` on `tokens`, each with the value it must reach. A pair with `schemes`
// is measured in those schemes only; a distance pair with `visions`, in those visions only, and
// with `min`, against that floor. An exception lowers the floor of a distance pair to its own
// `min` in its themes and visions; in each of them, it must hold a measure under the floor of
// the pair, or it is stale, dead or wider than its need.
export function gate(tokens, checks) {
  const { visions, pairs } = checks.deltaE;
  const floorOf = floors(checks);
  const exceptions = checkExceptions(checks, floorOf);
  // The places, an exception in a theme and a vision, where an exception holds a measure under the
  // floor of its pair.
  const held = new Set();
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
      for (const vision of visions) {
        for (const { pair, a, b, schemes, visions: only } of pairs) {
          if (!within(schemes) || (only !== undefined && !only.includes(vision))) continue;
          const index = exceptions.findIndex((found) => found.pair === pair && found.themes.includes(theme) && found.visions.includes(vision));
          const required = index === -1 ? floorOf.get(pair) : exceptions[index].min;
          const value = deltaE(colour(pair, a), colour(pair, b), vision);
          if (value < floorOf.get(pair)) held.add(`${index} ${theme} ${vision}`);
          results.push({ palette, pair, vision, value, required, pass: value >= required });
        }
      }
    }
  }
  exceptions.forEach(({ pair, themes, visions: only }, index) => {
    for (const theme of themes) {
      for (const vision of only) {
        if (!held.has(`${index} ${theme} ${vision}`)) {
          throw new Error(`deltaE.exceptions[${index}] (${pair}): no measure in ${theme}, ${vision} falls under ${floorOf.get(pair)}: the exception is not needed there`);
        }
      }
    }
  });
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
