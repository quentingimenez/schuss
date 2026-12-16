// The features that the style draws (features.mjs), from the reference resort: the GeoJSON that
// decision 0016 asks the core's API 2 to give.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { features } from '../features.mjs';

const BUNDLE = readFileSync(new URL('../../fixtures/pralouvet-1850/bundle.json', import.meta.url), 'utf8');
const pralouvet = () => JSON.parse(BUNDLE);
const find = (collection, id) => collection.features.find((feature) => feature.properties.id === id);

test('features gives the runs, lifts, stations and places of a bundle, as GeoJSON', () => {
  const found = features(pralouvet());
  assert.deepEqual(Object.keys(found), ['runs', 'lifts', 'stations', 'pois']);
  for (const collection of Object.values(found)) assert.equal(collection.type, 'FeatureCollection');
  // fixtures/pralouvet-1850/README.md: 13 runs, 8 lifts, a place of each of the 14 kinds.
  assert.deepEqual([found.runs, found.lifts, found.pois].map((collection) => collection.features.length), [13, 8, 14]);
  // Le Mur du Loup, in two segments, from bundle.json; positions lose their elevation.
  assert.deepEqual(find(found.runs, 'r-mur-du-loup'), {
    type: 'Feature',
    geometry: {
      type: 'MultiLineString',
      coordinates: [
        [[6.81278, 45.33938], [6.80831, 45.3437], [6.80383, 45.34865]],
        [[6.80383, 45.34865], [6.8, 45.35]],
      ],
    },
    properties: { id: 'r-mur-du-loup', name: 'Le Mur du Loup', ref: '12', kind: 'downhill', difficulty: 'advanced', convention: 'europe' },
  });
  assert.deepEqual(find(found.lifts, 'l-telecabine-du-pralouvet'), {
    type: 'Feature',
    geometry: { type: 'LineString', coordinates: [[6.8, 45.35], [6.8179, 45.3455]] },
    properties: { id: 'l-telecabine-du-pralouvet', name: 'Télécabine du Pralouvet', ref: 'A', kind: 'gondola' },
  });
  assert.deepEqual(find(found.stations, 'n-crete'), {
    type: 'Feature',
    geometry: { type: 'Point', coordinates: [6.81278, 45.33938] },
    properties: { id: 'n-crete', name: 'Crête des Louves' },
  });
  assert.deepEqual(find(found.pois, 'p-toilettes-plan-du-loup'), {
    type: 'Feature',
    geometry: { type: 'Point', coordinates: [6.81758, 45.34559] },
    properties: { id: 'p-toilettes-plan-du-loup', kind: 'toilets', name: null },
  });
});

test('a station is each end of a lift, once, even where two lifts meet', () => {
  // The ends of the 8 lifts of bundle.json, in order: the village starts the gondola and the
  // magic carpet, n-bois-bas the chair lift and the drag lift of Les Bois, and n-marmottons-haut
  // ends one T-bar and starts the other.
  const ids = features(pralouvet()).stations.features.map((feature) => feature.properties.id);
  assert.deepEqual(ids, [
    'n-village', 'n-plan-du-loup', 'n-combe-bas', 'n-crete', 'n-bois-bas', 'n-bois-replat', 'n-bois-haut',
    'n-marmottons-bas', 'n-marmottons-haut', 'n-jonction-du-loup', 'n-oursons-haut', 'n-plateau-bas', 'n-fil-neige-haut',
  ]);
});

test('features keeps an unknown value as null and changes nothing in the bundle', () => {
  const bundle = pralouvet();
  const found = features(bundle);
  assert.deepEqual(bundle, pralouvet());
  assert.deepEqual(find(found.runs, 'r-liaison-du-plan').properties, {
    id: 'r-liaison-du-plan', name: 'Liaison du Plan', ref: null, kind: 'connection', difficulty: null, convention: 'europe',
  });
  bundle.resort.difficulty_convention = 'north_america';
  assert.ok(features(bundle).runs.features.every((feature) => feature.properties.convention === 'north_america'));
});
