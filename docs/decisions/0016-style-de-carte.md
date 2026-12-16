# 0016 : le style de carte

- Date : 16 décembre 2026
- Statut : proposé

## Contexte

Les trois apps dessinent la carte avec MapLibre (MapLibre GL JS, MapLibre Native sur iOS et
Android). Un seul style, écrit une fois, leur évite trois dessins qui divergent. Ses couleurs
sont celles de l'identité ([décision 0001](0001-identite-deux-themes.md)), dans les quatre
palettes de `design/dist/` ([décision 0010](0010-couloir-design.md)). Le couloir design possède
`style/`.

## Choix

**Quatre fichiers JSON générés.** `style/dist/givre-light.json`, `givre-dark.json`,
`poudreuse-light.json` et `poudreuse-dark.json` suivent la spec de style MapLibre 8.
`style/build.mjs` les écrit depuis `design/dist/schuss-theme.css` : aucune couleur n'est écrite
à la main, chacune est un jeton. Les mêmes commandes que `design/` : `npm --prefix style run
build`, et `run check`, qui compare sans écrire. `style.yml` et `cargo xtask verify` le
rejouent (`style-npm`, `style-tests`, `style-dist`, `style-audit`, et `style-mutation`).

**Comment une app le charge.**
- Elle choisit le fichier de son thème et de son schéma, et change de fichier avec eux.
- Elle remplit chaque source GeoJSON avec `setData` : les sources sont vides dans le fichier.
- Elle remplace l'URL de `glyphs` (`glyphs/{fontstack}/{range}.pbf`, relative) par celle de ses
  glyphes. Le style demande `Archivo SemiBold`.
- Elle ajoute les images que le style nomme (`addImage`, en SDF : le style les colore), tant
  qu'il n'a pas de sprite : `difficulty-circle`, `difficulty-square`, `difficulty-triangle`,
  `difficulty-diamond`, `difficulty-double-diamond`, et `poi-<kind>` pour chaque type de lieu
  du paquet.

**Les sources.** `runs`, `lifts`, `stations` et `pois`. La forme de leurs objets est une
demande à l'API 2 du cœur (vague 2), positions `[lon, lat]` sans altitude :
- `runs` : un `MultiLineString` par piste, propriétés `id`, `name`, `ref`, `kind`,
  `difficulty`, `convention` (celle du domaine) ;
- `lifts` : un `LineString` par remontée, propriétés `id`, `name`, `ref`, `kind` ;
- `stations` : un `Point` par gare (chaque bout d'une remontée, une fois), propriétés `id`
  (le nœud), `name` ;
- `pois` : un `Point` par lieu, propriétés `id`, `kind`, `name`.
Une valeur inconnue reste `null`. `style/features.mjs` donne déjà cette forme depuis un paquet,
pour la page de revue.

**Les couches, de bas en haut.** `background` (le fond de carte, `mapBase`), `slot-relief` et
`slot-basemap`, `run-casings`, `runs`, `runs-unrated`, `lifts`, `stations`, `pois`,
`run-pictograms`, `run-labels`, `lift-labels`, `poi-labels`. Les deux `slot-*` sont des
couches vides et cachées : le relief et le fond de plan s'insèrent sous elles
(`addLayer(layer, 'slot-relief')`), sous les pistes.

**La difficulté.** Chaque convention donne une couleur, un liseré et un pictogramme :

| Difficulté OSM | Europe | Amérique du Nord | Japon |
|---|---|---|---|
| `novice` | verte, rond | verte, rond | verte, rond |
| `easy` | bleue, carré | verte, rond | verte, rond |
| `intermediate` | rouge, triangle | bleue, carré | rouge, triangle |
| `advanced` | noire, losange | noire, losange | noire, losange |
| `expert` | neutre | double noire, double losange | neutre |

Tout le reste (`freeride`, `extreme`, `null`, une convention inconnue) est neutre : trait gris
(`text2`) en tirets, sans pictogramme. Une piste n'a jamais une couleur qu'elle n'a pas sur le
terrain. Le pictogramme et les tirets donnent la difficulté sans la couleur. La noire a le
liseré `runCasingBlack`, qui la détache du fond sombre. En sombre, son pictogramme reste noir,
cerné de 2 px de ce liseré (#848B94), au choix de l'utilisateur le 16 décembre 2026 ; en clair,
chaque pictogramme garde un contour de 1 px.

**Les noms.** Pistes et remontées le long du trait, lieux sous leur pastille ; texte `label`
sur un halo `halo`. Les tests demandent, dans les quatre palettes, un contraste AAA (7) des noms
sur le fond et sur le halo, et de 3 pour chaque trait (ou son liseré) sur le fond.

**La page de revue.** `style/review.html`, générée aussi, montre Pralouvet 1850 dans les quatre
styles côte à côte. Elle prend MapLibre GL JS 5.24.2 sur unpkg, épinglé par son empreinte, les
glyphes du serveur de démonstration de MapLibre, et dessine elle-même les pictogrammes.

## Pas encore

Les pastilles des lieux forment une couche `circle`, et MapLibre ne soumet que les couches
`symbol` à la détection des collisions : des lieux au même endroit se superposent. Aucun réglage
de collision ne l'évite. Il faut que la pastille fasse partie de l'icône du lieu, une image en
deux couleurs par type et par palette, ce que donnera le sprite de J1 ; regrouper les lieux de
la source (`cluster`) en serait une autre voie, à décider.

- Vague 2 : l'API 2 du cœur donne les sources ; la forme ci-dessus devient un contrat.
- J1 : le fond de plan (tuiles vectorielles, PMTiles), le relief (ombrage et courbes, jetons
  `mapLo`, `mapHi`, `contour`, `contourIdx`), les glyphes d'Archivo, le sprite des
  pictogrammes de `design/`, le traitement gravé de Givre et tramé de Poudreuse
  ([identité](../identite.md)).
