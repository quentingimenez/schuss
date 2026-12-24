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

**`style/dist/` est un contrat.** Les apps lisent ces fichiers comme `design/dist/` : les noms
des sources, des couches `slot-*`, de la couche `runs-difficulty` (l'option d'accessibilité,
plus bas), des images (`run_<niveau>`, `place_<kind>`, et `lift_<kind>` à venir) et de la police
en font partie. Le couloir design les régénère dans sa propre PR, qui le signale ; renommer ou
retirer l'un de ces noms demande une note de décision.

**Comment une app le charge.**
- Elle choisit le fichier de son thème et de son schéma, et change de fichier avec eux.
- Elle remplit chaque source GeoJSON avec `setData` : les sources sont vides dans le fichier.
- Elle remplace l'URL de `glyphs` (`glyphs/{fontstack}/{range}.pbf`, relative) par celle de ses
  glyphes. Le style demande `Archivo SemiBold`.
- Elle ajoute les images que le style nomme (`addImage`), tant qu'il n'a pas de sprite. Ce sont
  les dessins de `design/dist/pictograms`, sous leur nom sans le schéma : un style est une seule
  palette, et l'app lui donne le dessin de son schéma.
  - `place_<kind>` pour chaque type de lieu du paquet, en SDF : le style le colore (`poiFg`).
  - Pour l'option d'accessibilité : `run_green`, `run_blue`, `run_red`, `run_black`,
    `run_double_black`, `run_freeride` et `run_extreme`, dans leurs couleurs : le style ne les
    colore ni ne les cerne. Ils servent aussi à la légende, à la fiche d'une piste et aux listes.
- Pour l'option d'accessibilité, désactivée par défaut, elle montre la couche
  `runs-difficulty` : `setLayoutProperty('runs-difficulty', 'visibility', 'visible')`, et
  `'none'` pour la cacher. Le réglage et son texte viennent avec J1, dans les apps.

**Les sources.** `runs`, `lifts`, `stations` et `pois`. La forme de leurs objets est une
demande à l'API 2 du cœur (vague 2), positions `[lon, lat]` sans altitude :
- `runs` : un `MultiLineString` par piste, propriétés `id`, `name`, `ref`, `kind`,
  `difficulty`, `convention` (celle du domaine) ;
- `lifts` : un `LineString` par remontée, propriétés `id`, `name`, `ref`, `kind` ;
- `stations` : un `Point` par gare (chaque bout d'une remontée, une fois), propriétés `id`
  (le nœud), `name` ;
- `pois` : un `Point` par lieu, propriétés `id`, `kind`, `name`.
Une valeur inconnue reste `null`. `style/features.mjs` donne déjà cette forme depuis un paquet,
pour la page de revue. Chaque source porte le crédit des données
([données](../donnees.md#lattribution)) : « © OpenStreetMap contributors, OpenSkiMap », avec un
lien vers https://www.openstreetmap.org/copyright. Sur la page de revue, MapLibre l'affiche une
seule fois. Une app coupe ce crédit et dessine le sien, une seule ligne
([décision 0020](0020-credit-de-la-carte.md)).

**Les couches, de bas en haut.** `background` (le fond de carte, `mapBase`), `slot-relief` et
`slot-basemap`, `run-casings`, `runs`, `runs-dashed`, `runs-unrated`, `lifts`, `stations`,
`pois`, `runs-difficulty` (cachée), `run-labels`, `lift-labels`, `poi-labels`. Les deux
`slot-*` sont des couches vides et cachées : le relief et le fond de plan s'insèrent sous elles
(`addLayer(layer, 'slot-relief')`), sous les pistes.

**La difficulté.** Chaque convention donne une couleur, un liseré et un pictogramme. Sur la
carte, la couleur de la piste donne sa difficulté ; le pictogramme va dans la légende, au choix
de l'utilisateur le 16 décembre 2026 ([décision 0018](0018-pictogrammes-de-la-carte.md)).
`legend` de `style/style.mjs` les donne tels que la carte les dessine :

| Difficulté OSM | Europe | Amérique du Nord | Japon |
|---|---|---|---|
| `novice` | verte, `run_green` | verte, `run_green` | verte, `run_green` |
| `easy` | bleue, `run_blue` | verte, `run_green` | verte, `run_green` |
| `intermediate` | rouge, `run_red` | bleue, `run_blue` | rouge, `run_red` |
| `advanced` | noire, `run_black` | noire, `run_black` | noire, `run_black` |
| `expert` | double noire, `run_double_black` | double noire, `run_double_black` | double noire, `run_double_black` |
| `freeride` | jaune en tirets, `run_freeride` | jaune en tirets, `run_freeride` | jaune en tirets, `run_freeride` |
| `extreme` | noire en tirets, `run_extreme` | noire en tirets, `run_extreme` | noire en tirets, `run_extreme` |

Ce sont les niveaux de [`contracts/README.md`](../../contracts/README.md#la-difficulté) : un
test du style lit ce tableau et vérifie que chaque difficulté y prend son niveau.

Les dessins viennent de `design/dist/pictograms`, tels que l'utilisateur les a choisis sur la
planche ([décision 0018](0018-pictogrammes-de-la-carte.md)) : le freeride est un losange jaune
avec une trace en S et un contour d'encre ([décision 0019](0019-jaune-du-freeride.md)),
l'extrême deux losanges avec un « ! ». En sombre, chaque niveau noir garde un contour de 2 px de
`runCasingBlack` (#848B94), qui le détache du fond. Le freeride a son contour d'encre
(`runBlack`) dans les deux schémas : en clair, son jaune ne se pose jamais seul sur un fond
([design](../../design/README.md)). Les autres n'ont pas de contour. `legend` le dit (`outline`,
dans le liseré de la piste), et un test compare chaque niveau de la légende à son dessin : sa
couleur, la couleur et la largeur de son contour. Un autre test vérifie que chaque image nommée
par le style a son dessin dans `design/dist/pictograms`, et que chaque dessin y est nommé.

Une difficulté connue ne ressemble jamais à une difficulté inconnue : `expert`, `freeride` et
`extreme` gardent leur niveau partout, jamais gris ni orange : l'expert et l'extrême en noir,
le freeride en jaune (`runFreeride`, #F5C518 en clair, #FFD23F en sombre,
[décision 0019](0019-jaune-du-freeride.md)), en tirets comme l'extrême, sur un liseré d'encre
(`runBlack`), comme son pictogramme. Seule une difficulté `null`, inconnue ou hors de la
convention est neutre : trait gris (`text2`) en tirets, sans pictogramme. Une piste n'a jamais
une couleur qu'elle n'a pas sur le terrain. La noire a le liseré `runCasingBlack`, qui la
détache du fond sombre.

**L'option d'accessibilité.** Pour qui ne distingue pas les couleurs, une option des apps,
désactivée par défaut, montre les pictogrammes sur la carte : ils attendent, le long de chaque
piste classée, dans la couche cachée `runs-difficulty`. Avec eux et les tirets, la difficulté se
lit sans la couleur. Sans l'option, la carte ne dessine que les pictogrammes dont elle a
besoin : ceux des lieux (`place_<kind>`), seul indice de ce qu'est un lieu, et, avec les
dessins de J1, ceux des types de remontées (`lift_<kind>`), pour voir tout de suite quelle
remontée c'est. Les `run_*` ne sont que dans la couche cachée. Un test le garde : toute autre
image d'une couche visible le fait échouer. La
[décision 0018](0018-pictogrammes-de-la-carte.md) fixe ces règles pour toute la carte.

**Les pistes dessinées.** Celles du domaine alpin : `kind` vaut `downhill` ou `connection`.
Les autres (`nordic`, `skitour`, `sled`, `hike`, `playground`) et les snowparks (`snow_park`)
restent dans le paquet, sans être dessinés : la carte les montre à partir du J4
([cadrage](../cadrage.md#fonctionnalités-par-jalon), [connexité](../specs/connexite.md)). Un
snowpark dans la couleur de sa difficulté se lirait comme une piste. Toutes les pistes ont la
même largeur. Une remontée prend la couleur des remontées, le jeton `lift` (presque noir en
clair, presque blanc en sombre), et un trait deux fois plus fin qu'une piste au plus, à tout
zoom.

**Les noms.** Pistes et remontées le long du trait, au milieu (`line-center`), lieux sous leur
pastille ; texte `label` sur un halo `halo`. Placé le long du trait (`line`), le premier nom
part près du début de la ligne, à la gare où noms, lieux et pictogrammes se heurtent : sur
Pralouvet, au zoom 14, pictogrammes affichés, 6 noms de pistes et 1 de remontée s'affichaient,
contre 8 et 3 au milieu.
Un nom plus long que son trait ne s'affiche pas : MapLibre le place au zoom entier de la tuile,
où le trait est jusqu'à deux fois plus court. Vu en entier (zoom 13 environ), le domaine ne
montre donc que quelques noms. Les tests demandent, dans les quatre palettes, un contraste AAA
(7) des noms sur le fond et sur le halo, et de 3 pour chaque trait (ou son liseré) et chaque
pictogramme (ou son contour) sur le fond.

**La page de revue.** `style/review.html`, générée aussi, montre Pralouvet 1850 dans les quatre
styles côte à côte, chacun avec sa légende, sur les couleurs de Givre clair (`bg`, `text`). Son
titre est le nom de la station du paquet. Une case montre les pictogrammes sur les cartes, comme
l'option. Elle prend MapLibre GL JS 5.24.2 sur unpkg, épinglé par son empreinte, et les glyphes
du serveur de démonstration de MapLibre. Ses pictogrammes sont les dessins de
`design/dist/pictograms`, comme dans les apps : ceux du schéma de chaque carte, les lieux dans
l'encre `poiFg`. Elle n'en dessine aucun elle-même : tant que ce dossier manque, elle n'en montre
aucun, et la légende garde leur place vide.

## Pas encore

Les pastilles des lieux forment une couche `circle`, et MapLibre ne soumet que les couches
`symbol` à la détection des collisions : des lieux au même endroit se superposent. Aucun réglage
de collision ne l'évite. Il faut que la pastille fasse partie de l'icône du lieu, une image en
deux couleurs par type et par palette, ce que donnera le sprite de J1 ; regrouper les lieux de
la source (`cluster`) en serait une autre voie, à décider.

- Vague 2 : l'API 2 du cœur donne les sources ; la forme ci-dessus devient un contrat.
- J1 : le fond de plan (tuiles vectorielles, PMTiles), le relief (ombrage et courbes, jetons
  `mapLo`, `mapHi`, `contour`, `contourIdx`), les glyphes d'Archivo, le sprite des
  pictogrammes de `design/dist/pictograms`, le traitement gravé de Givre et tramé de Poudreuse
  ([identité](../identite.md)) ; les remontées par type et le sens de montée
  ([cadrage](../cadrage.md)), qui ont encore toutes le même trait : les pictogrammes des types
  de remontées (`lift_<kind>`) sur la carte, leur placement à choisir sur un rendu montré à
  l'utilisateur ; le réglage de l'option d'accessibilité et son texte, dans les apps.
- J4 : les autres activités (ski de fond, luge, ski de rando…) et les snowparks, chacun avec un
  dessin à lui.
