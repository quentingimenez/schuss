// The review page (review.html): the reference resort drawn by the four styles, side by side, each
// with the legend of its difficulties, to look at in a browser. MapLibre GL JS comes from unpkg,
// pinned by its hash. The glyphs of Archivo come with J1 and the pictograms with design/dist
// (decision 0016): until then the page reads the glyphs of the demo server of MapLibre, and draws
// the pictograms itself, as stand-in shapes. A box shows the pictograms of the levels on the maps,
// as the option of the apps does.

const MAPLIBRE = 'https://unpkg.com/maplibre-gl@5.24.2/dist/maplibre-gl';
const SCRIPT = 'sha384-X6kbdejl82fAIaiA17OIV7LfhWyT6rQvwuUjE6h1+vcrMM+DMjVkzy6lgHDrNksF';
const SHEET = 'sha384-uTttxo/aOKbdE5RlD/SPzSDoDmNvGlUYPjONi2MN/b7c9HPSvW07OIuyP7uL6jxK';
const CAPTIONS = { 'givre-light': 'Givre clair', 'givre-dark': 'Givre sombre', 'poudreuse-light': 'Poudreuse clair', 'poudreuse-dark': 'Poudreuse sombre' };

// The script of the page: each map gets the features, the glyphs of the demo server and the
// pictograms it asks for: those of the places as signed distance fields that the style colours,
// those of the levels drawn in their colours, as the drawings of design/dist/pictograms will be.
const SCRIPT_BODY = `const data = JSON.parse(document.getElementById('data').textContent);
// Each pictogram in a square of 48 pixels of its image, 16 on the map, drawn smaller by SHRINK: the
// square is also what MapLibre keeps clear of other symbols.
const RATIO = 3;
const SHRINK = 0.85;
// The pictograms of the levels, until the drawings of design/dist/pictograms: the shape of each,
// and the mark drawn on it in the casing of its run, a track in S for the freeride, a "!" for the
// extreme.
const diamond = (c, x, rx, ry) => { c.moveTo(x, 24 - ry); c.lineTo(x + rx, 24); c.lineTo(x, 24 + ry); c.lineTo(x - rx, 24); c.closePath(); };
const SHAPES = {
  run_green: (c) => c.arc(24, 24, 15, 0, 2 * Math.PI),
  run_blue: (c) => c.rect(10, 10, 28, 28),
  run_red: (c) => { c.moveTo(24, 7); c.lineTo(41, 38); c.lineTo(7, 38); c.closePath(); },
  run_black: (c) => diamond(c, 24, 19, 19),
  run_double_black: (c) => { diamond(c, 14, 10, 12); diamond(c, 34, 10, 12); },
  run_freeride: (c) => diamond(c, 24, 19, 19),
  run_extreme: (c) => { diamond(c, 14, 10, 12); diamond(c, 34, 10, 12); },
};
const MARKS = {
  run_freeride: (c) => { c.moveTo(29, 13); c.bezierCurveTo(12, 17, 36, 31, 19, 35); },
  run_extreme: (c) => { for (const x of [14, 34]) { c.moveTo(x, 16); c.lineTo(x, 25); c.moveTo(x, 31); c.lineTo(x, 31.5); } },
};
// The names of the levels in the legend.
const NAMES = { green: 'Verte', blue: 'Bleue', red: 'Rouge', black: 'Noire', doubleBlack: 'Double noire', freeride: 'Freeride', extreme: 'Extrême' };
// The pictogram of a level of the legend, in its colour, with the inner outline it carries in the
// casing of its run: 2 pixels of the map are 2 × RATIO of the image.
function level(entry) {
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 48;
  const c = canvas.getContext('2d');
  c.translate(24, 24);
  c.scale(SHRINK, SHRINK);
  c.translate(-24, -24);
  c.beginPath();
  SHAPES[entry.pictogram](c);
  c.fillStyle = entry.colour;
  c.fill();
  if (entry.outline > 0) {
    c.save();
    c.clip();
    c.strokeStyle = entry.casing;
    c.lineWidth = (2 * entry.outline * RATIO) / SHRINK;
    c.stroke();
    c.restore();
  }
  if (MARKS[entry.pictogram]) {
    c.beginPath();
    MARKS[entry.pictogram](c);
    c.strokeStyle = entry.casing;
    c.lineWidth = 6;
    c.lineCap = 'round';
    c.stroke();
  }
  return canvas;
}
// The pictogram of a place as MapLibre reads a signed distance field (that of TinySDF, radius 8,
// cutoff 0.25): 192 on its edge, 32 more or less for each pixel of the map inside or outside it.
// Until the sprite, every place has the same dot.
function image() {
  const size = 48;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = size;
  const c = canvas.getContext('2d');
  c.beginPath();
  c.arc(24, 24, 11 * SHRINK, 0, 2 * Math.PI);
  c.fill();
  const shape = c.getImageData(0, 0, size, size).data;
  const inside = (x, y) => x >= 0 && y >= 0 && x < size && y < size && shape[(y * size + x) * 4 + 3] >= 128;
  // The pixels of each side of the edge: outside, then inside.
  const edges = [[], []];
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const own = inside(x, y);
      if ([[1, 0], [-1, 0], [0, 1], [0, -1]].some(([dx, dy]) => inside(x + dx, y + dy) !== own)) edges[Number(own)].push([x, y]);
    }
  }
  const field = new ImageData(size, size);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const own = inside(x, y);
      let nearest = Infinity;
      for (const [ex, ey] of edges[Number(!own)]) nearest = Math.min(nearest, Math.hypot(ex - x, ey - y));
      const distance = ((own ? -1 : 1) * (nearest - 0.5)) / RATIO;
      const at = (y * size + x) * 4;
      field.data.fill(255, at, at + 3);
      field.data[at + 3] = Math.max(0, Math.min(255, Math.round(192 - 32 * distance)));
    }
  }
  return field;
}
for (const [name, style] of Object.entries(data.styles)) {
  style.glyphs = 'https://demotiles.maplibre.org/font/{fontstack}/{range}.pbf';
  for (const layer of style.layers) if (layer.layout?.['text-font']) layer.layout['text-font'] = ['Open Sans Semibold'];
  for (const [source, collection] of Object.entries(data.features)) style.sources[source].data = collection;
  const map = new maplibregl.Map({ container: name, style, bounds: data.bbox, fitBoundsOptions: { padding: 24 }, attributionControl: { compact: false, customAttribution: data.attribution } });
  // Each map by its palette, for a script that renders the page and checks what it draws.
  (window.schussMaps ??= {})[name] = map;
  map.on('styleimagemissing', ({ id }) => {
    const entry = data.legends[name].find((found) => found.pictogram === id);
    if (entry === undefined) map.addImage(id, image(), { sdf: true, pixelRatio: RATIO });
    else map.addImage(id, level(entry).getContext('2d').getImageData(0, 0, 48, 48), { pixelRatio: RATIO });
  });
  document.getElementById(name).after(legend(style, data.legends[name]));
}
document.getElementById('pictograms').addEventListener('change', ({ target }) => {
  for (const map of Object.values(window.schussMaps)) map.setLayoutProperty('runs-difficulty', 'visibility', target.checked ? 'visible' : 'none');
});
// A canvas of width × height pixels of the page, drawn by draw(context) at twice that.
function canvas(width, height, draw) {
  const found = document.createElement('canvas');
  [found.width, found.height] = [width * 2, height * 2];
  [found.style.width, found.style.height] = [width + 'px', height + 'px'];
  const c = found.getContext('2d');
  c.scale(2, 2);
  draw(c);
  return found;
}
// The legend of a map: for each level, its line as the map draws it, its pictogram, its name and
// the difficulties it gives; on the background and in the names of the map.
function legend(style, entries) {
  const paint = (id) => style.layers.find((layer) => layer.id === id).paint;
  const list = document.createElement('ul');
  list.className = 'legend';
  list.style.background = paint('background')['background-color'];
  list.style.color = paint('run-labels')['text-color'];
  for (const entry of entries) {
    const item = document.createElement('li');
    item.append(canvas(40, 24, (c) => {
      c.lineCap = 'butt';
      for (const [colour, width, dashes] of [[entry.casing, 4.5, []], [entry.colour, 2.5, entry.dashed ? [5, 3.75] : []]]) {
        c.beginPath();
        c.setLineDash(dashes);
        c.strokeStyle = colour;
        c.lineWidth = width;
        c.moveTo(3, 12);
        c.lineTo(37, 12);
        c.stroke();
      }
    }));
    const picture = entry.pictogram === null ? Object.assign(document.createElement('canvas'), { width: 48, height: 48 }) : level(entry);
    picture.style.width = picture.style.height = '32px';
    item.append(picture);
    const name = document.createElement('span');
    name.textContent = (NAMES[entry.rating] ?? 'Difficulté inconnue') + (entry.difficulties.length > 0 ? ' (' + entry.difficulties.join(', ') + ')' : '');
    item.append(name);
    list.append(item);
  }
  return list;
}`;

// The page, for `styles` by name, each with its legend in `legends`, on the `features` of
// `bundle`, in the colours of `palette`.
export function review(styles, features, bundle, palette, legends) {
  const data = { styles, features, bbox: bundle.resort.bbox, attribution: bundle.attribution, legends };
  const maps = Object.keys(styles).map((name) => `<figure><figcaption>${CAPTIONS[name]}</figcaption><div class="map" id="${name}"></div></figure>`);
  return `<!doctype html>
<!-- Generated by style/build.mjs from design/dist/ and fixtures/pralouvet-1850/: do not edit. -->
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Schuss : le style de carte, à relire</title>
<link rel="stylesheet" href="${MAPLIBRE}.css" integrity="${SHEET}" crossorigin="anonymous">
<script src="${MAPLIBRE}.js" integrity="${SCRIPT}" crossorigin="anonymous"></script>
<style>
body { margin: 0; font: 15px/1.45 system-ui, sans-serif; color: ${palette.text}; background: ${palette.bg}; }
header { max-width: 72rem; padding: 1rem 1.25rem 0; }
main { display: grid; grid-template-columns: repeat(auto-fit, minmax(26rem, 1fr)); gap: 1rem; padding: 1rem; }
figure { margin: 0; }
figcaption { font-weight: 600; padding: 0 0 0.4rem; }
.map { height: 34rem; border-radius: 0.75rem; overflow: hidden; }
.legend { display: flex; flex-wrap: wrap; gap: 0.25rem 1rem; list-style: none; margin: 0.5rem 0 0; padding: 0.6rem 0.8rem; border-radius: 0.75rem; }
.legend li { display: flex; align-items: center; gap: 0.35rem; }
</style>
</head>
<body>
<header>
<h1>Pralouvet 1850, dans les quatre palettes</h1>
<p>Les styles de <code>style/dist/</code> tels quels, sur la station de référence, sans relief ni fond de carte (J1). Pour cette page seulement : les noms sont en Open Sans, servie par MapLibre, en attendant les glyphes d’Archivo, et les pictogrammes sont des formes provisoires en attendant les dessins de <code>design/dist/</code>. Sur la carte, la couleur d’une piste donne sa difficulté, et son pictogramme est dans la légende ; l’option d’accessibilité des apps le montre aussi sur la carte.</p>
<p><label><input type="checkbox" id="pictograms"> Pictogrammes des difficultés sur la carte (l’option d’accessibilité)</label></p>
</header>
<main>
${maps.join('\n')}
</main>
<script type="application/json" id="data">${JSON.stringify(data).replace(/</g, '\\u003c')}</script>
<script>
${SCRIPT_BODY}
</script>
</body>
</html>
`;
}
