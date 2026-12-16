// The features of a resort that the style draws, from a bundle of format 1, as GeoJSON: what
// decision 0016 asks the core's API 2 to give, one collection for each source of the style.
// MapLibre draws in two dimensions: positions keep their longitude and latitude only.

const position = ([lon, lat]) => [lon, lat];
const feature = (geometry, properties) => ({ type: 'Feature', geometry, properties });
const point = ({ lon, lat }) => ({ type: 'Point', coordinates: [lon, lat] });
const collection = (features) => ({ type: 'FeatureCollection', features });

export function features(bundle) {
  const convention = bundle.resort.difficulty_convention;
  const nodes = new Map(bundle.nodes.map((node) => [node.id, node]));
  // Each end of a lift, once, in the order of the lifts.
  const stations = [...new Set(bundle.lifts.flatMap((lift) => [lift.from, lift.to]))].map((id) => nodes.get(id));
  return {
    runs: collection(
      bundle.runs.map(({ id, name, ref, kind, difficulty, segments }) =>
        feature({ type: 'MultiLineString', coordinates: segments.map(({ line }) => line.map(position)) }, { id, name, ref, kind, difficulty, convention }),
      ),
    ),
    lifts: collection(
      bundle.lifts.map(({ id, name, ref, kind, line }) => feature({ type: 'LineString', coordinates: line.map(position) }, { id, name, ref, kind })),
    ),
    stations: collection(stations.map((node) => feature(point(node), { id: node.id, name: node.name }))),
    pois: collection(bundle.pois.map((poi) => feature(point(poi), { id: poi.id, kind: poi.kind, name: poi.name }))),
  };
}
