// The review page (review.html): a resort drawn by the four styles, side by side, each
// with the legend of its difficulties, to look at in a browser. MapLibre GL JS comes from unpkg,
// pinned by its hash. The pictograms are the drawings of design/dist/pictograms, as the apps add
// them (decision 0016); the glyphs of Archivo come with J1: until then the page reads those of the
// demo server of MapLibre. A box shows the pictograms of the levels on the maps, as the option of
// the apps does.

const MAPLIBRE = 'https://unpkg.com/maplibre-gl@5.24.2/dist/maplibre-gl';
const SCRIPT = 'sha384-X6kbdejl82fAIaiA17OIV7LfhWyT6rQvwuUjE6h1+vcrMM+DMjVkzy6lgHDrNksF';
const SHEET = 'sha384-uTttxo/aOKbdE5RlD/SPzSDoDmNvGlUYPjONi2MN/b7c9HPSvW07OIuyP7uL6jxK';
const CAPTIONS = { 'givre-light': 'Givre clair', 'givre-dark': 'Givre sombre', 'poudreuse-light': 'Poudreuse clair', 'poudreuse-dark': 'Poudreuse sombre' };

// Each pictogram at 16 pixels of the map, drawn at 3 pixels of the image for one of the map.
const SIZE = 16;
const RATIO = 3;
// The schemes of the drawings of design/dist/pictograms, the last word of their names.
const SCHEMES = ['light', 'dark'];

// Throws `message`, where a value is expected.
const fail = (message) => {
  throw new Error(message);
};

// The pictograms of a map in `scheme`, by image name, from `files` of design/dist/pictograms
// (file name → SVG): a drawing of a scheme, `<name>_<scheme>.svg`, goes under `<name>` for its own
// scheme only, any other under its own name. Each takes its size on the map, and a one-colour
// drawing (`currentColor`) the colour `ink` that the style gives it.
export function images(files, scheme, ink) {
  const found = {};
  for (const [file, svg] of Object.entries(files)) {
    if (!file.endsWith('.svg')) continue;
    const words = file.slice(0, -'.svg'.length).split('_');
    const own = SCHEMES.includes(words.at(-1)) ? words.pop() : scheme;
    if (own === scheme) found[words.join('_')] = sized(file, svg).replaceAll('currentColor', ink);
  }
  return found;
}

// `svg`, of `file`, at SIZE × RATIO pixels: the width and height of its root, nothing inside it.
function sized(file, svg) {
  const [root] = svg.match(/<svg\b[^>]*>/) ?? fail(`${file}: no <svg>`);
  const has = (attribute) => new RegExp(`\\s${attribute}="[^"]*"`).test(root);
  if (!has('width') || !has('height')) fail(`${file}: no width and height on its <svg>`);
  const pixels = SIZE * RATIO;
  return svg.replace(root, root.replace(/(\s)width="[^"]*"/, `$1width="${pixels}"`).replace(/(\s)height="[^"]*"/, `$1height="${pixels}"`));
}

// The names of the levels in the legend.
const NAMES = { green: 'Verte', blue: 'Bleue', red: 'Rouge', black: 'Noire', doubleBlack: 'Double noire', freeride: 'Freeride', extreme: 'Extrême' };
const escaped = (text) => String(text).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const paintOf = (style, id) => style.layers.find((layer) => layer.id === id).paint;

// The legend of a map in `style`, from its `entries` (legend in style.mjs): for each level, its
// line as the map draws it, its pictogram among `pictures`, its name and the difficulties it gives,
// on the background and in the names of the map. Without the drawing of a level, an empty square
// keeps the names aligned.
export function legendMarkup(style, entries, pictures) {
  const items = entries.map((entry) => {
    const dashes = entry.dashed ? ' stroke-dasharray="5 3.75"' : '';
    const ends = 'x1="3" y1="12" x2="37" y2="12"';
    const line = `<svg width="40" height="24" aria-hidden="true"><line ${ends} stroke="${entry.casing}" stroke-width="4.5"/><line ${ends} stroke="${entry.colour}" stroke-width="2.5"${dashes}/></svg>`;
    const drawing = Object.hasOwn(pictures, entry.pictogram) ? pictures[entry.pictogram] : undefined;
    const picture = drawing === undefined ? '<span class="pictogram"></span>' : `<img class="pictogram" alt="" src="data:image/svg+xml;base64,${Buffer.from(drawing).toString('base64')}">`;
    const name = (NAMES[entry.rating] ?? 'Difficulté inconnue') + (entry.difficulties.length > 0 ? ` (${entry.difficulties.join(', ')})` : '');
    return `<li>${line}${picture}<span>${escaped(name)}</span></li>`;
  });
  return `<ul class="legend" style="background: ${paintOf(style, 'background')['background-color']}; color: ${paintOf(style, 'run-labels')['text-color']}">${items.join('')}</ul>`;
}

// The script of the page: each map gets the features, the glyphs of the demo server and the
// pictograms it asks for, decoded before it asks: MapLibre lays out a symbol only with an image it
// already has.
const SCRIPT_BODY = `const data = JSON.parse(document.getElementById('data').textContent);
const decode = ([id, svg]) => {
  const image = new Image();
  image.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
  return image.decode().then(() => [id, image]);
};
for (const [name, style] of Object.entries(data.styles)) {
  Promise.all(Object.entries(data.pictures[name]).map(decode)).then((decoded) => {
    const images = Object.fromEntries(decoded);
    style.glyphs = 'https://demotiles.maplibre.org/font/{fontstack}/{range}.pbf';
    for (const layer of style.layers) if (layer.layout?.['text-font']) layer.layout['text-font'] = ['Open Sans Semibold'];
    for (const [source, collection] of Object.entries(data.features)) style.sources[source].data = collection;
    const map = new maplibregl.Map({ container: name, style, bounds: data.bbox, fitBoundsOptions: { padding: 24 }, attributionControl: { compact: false } });
    // Each map by its palette, for a script that renders the page and checks what it draws.
    (window.schussMaps ??= {})[name] = map;
    map.on('styleimagemissing', ({ id }) => {
      if (Object.hasOwn(images, id)) map.addImage(id, images[id], { pixelRatio: ${RATIO} });
    });
  });
}
document.getElementById('pictograms').addEventListener('change', ({ target }) => {
  for (const map of Object.values(window.schussMaps ?? {})) map.setLayoutProperty('runs-difficulty', 'visibility', target.checked ? 'visible' : 'none');
});`;

// The page, for `styles` by name, each with its legend in `legends` and its pictures in
// `pictures`, on the `features` of `bundle`, in the colours of `palette`.
export function review(styles, features, bundle, palette, legends, pictures) {
  const data = { styles, features, bbox: bundle.resort.bbox, pictures };
  const resort = escaped(bundle.resort.name);
  const maps = Object.keys(styles).map((name) => `<figure><figcaption>${CAPTIONS[name]}</figcaption><div class="map" id="${name}"></div>${legendMarkup(styles[name], legends[name], pictures[name])}</figure>`);
  return `<!doctype html>
<!-- Generated by style/build.mjs from design/dist/ and fixtures/pralouvet-1850/: do not edit. -->
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Schuss : le style de carte sur ${resort}</title>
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
.legend .pictogram { flex: none; width: 24px; height: 24px; }
</style>
</head>
<body>
<header>
<h1>${resort}, dans les quatre palettes</h1>
<p>Les styles de <code>style/dist/</code> tels quels, sans relief ni fond de carte (J1). Pour cette page seulement : les noms sont en Open Sans, servie par MapLibre, en attendant les glyphes d’Archivo. Les pictogrammes sont les dessins de <code>design/dist/pictograms</code> ; sans eux, la page n’en montre aucun. Sur la carte, la couleur d’une piste donne sa difficulté, et son pictogramme est dans la légende ; l’option d’accessibilité des apps le montre aussi sur la carte.</p>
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
