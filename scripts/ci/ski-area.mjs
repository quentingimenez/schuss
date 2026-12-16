// Extracts one ski area from the GeoJSON exports of OpenSkiMap (ski_areas, runs, lifts), keeping
// each feature as the export writes it: the fixture of a test station (decision 0015).
//
//   node scripts/ci/ski-area.mjs <folder of the exports> <id of the ski area> <output folder>
//
// An export is a FeatureCollection with one feature per line, separated by commas, each on its own
// line or at the end of the feature's. It is read line by line: the runs of the world weigh close to a gigabyte, more than a
// string of Node can hold.
import { createReadStream, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { createInterface } from 'node:readline';

export const EXPORTS = ['ski_areas', 'runs', 'lifts'];

const HEADER = /^\{\s*"type"\s*:\s*"FeatureCollection"\s*,\s*"features"\s*:\s*\[$/;
const FOOTER = /^\]\s*\}$/;

// Whether `feature` is the ski area `id`, or one of its runs or lifts.
export function belongsTo(feature, id) {
  const { properties } = feature;
  if (properties.type === 'skiArea') return properties.id === id;
  return properties.skiAreas.some((area) => area.properties.id === id);
}

// The text of each feature of the ski area `id` in the lines of an export, in their order, as
// written. A line that is neither a feature, nor the first or last line of the collection, nor a
// comma, nor blank, is an error that names it.
export async function extract(lines, id) {
  const kept = [];
  let number = 0;
  for await (const line of lines) {
    number += 1;
    const trimmed = line.trim();
    if (trimmed === '' || trimmed === ',' || HEADER.test(trimmed) || FOOTER.test(trimmed)) continue;
    const text = (trimmed.endsWith(',') ? trimmed.slice(0, -1) : trimmed).trimEnd();
    let feature;
    try {
      feature = JSON.parse(text);
    } catch (error) {
      throw new Error(`line ${number}: not a feature: ${error.message}`);
    }
    if (feature?.type !== 'Feature') throw new Error(`line ${number}: not a feature`);
    if (belongsTo(feature, id)) kept.push(text);
  }
  return kept;
}

// A FeatureCollection of `features` (their texts), one per line, like the exports.
export function collection(features) {
  const body = features.length === 0 ? '' : `${features.join(',\n')}\n`;
  return `{"type":"FeatureCollection","features":[\n${body}]}\n`;
}

async function main([from, id, to]) {
  if (to === undefined) throw new Error('usage: ski-area.mjs <exports> <ski area id> <output>');
  mkdirSync(to, { recursive: true });
  for (const name of EXPORTS) {
    const input = createReadStream(join(from, `${name}.geojson`));
    const features = await extract(createInterface({ input, crlfDelay: Infinity }), id);
    if (name === 'ski_areas' && features.length !== 1) {
      throw new Error(`${features.length} ski areas have the id ${id}`);
    }
    writeFileSync(join(to, `${name}.geojson`), collection(features));
    console.log(`${name}: ${features.length}`);
  }
}

if (import.meta.main) await main(process.argv.slice(2));
