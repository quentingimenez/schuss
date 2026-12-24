# 0020 : le crédit de la carte

- Date : 24 décembre 2026
- Statut : accepté

## Contexte

Le crédit des données, « © OpenStreetMap contributors, OpenSkiMap »
([données](../donnees.md#lattribution)), est écrit à trois endroits :
- sur chaque source du style de carte (`style/dist/*.json`,
  [décision 0016](0016-style-de-carte.md)), avec son lien ;
- dans chaque paquet, `attribution`, que le contrat décrivait comme « la ligne de crédit que les
  apps montrent sur la carte » ;
- dans `strings/fr.json`, `map.attribution`, que la coquille web affiche déjà.

MapLibre ne traite pas le crédit du style de la même façon partout :
- Sur le web, MapLibre GL JS l'affiche. Une app qui le laisserait faire, et qui dessinerait
  aussi celui du paquet, le montrerait deux fois.
- Sur iOS et Android, MapLibre Native ne lit pas le crédit d'une source GeoJSON, et les quatre
  sources du style en sont. Son bouton d'attribution n'afficherait donc aucun crédit des
  données. Il ouvre une fenêtre dont le titre et les boutons viennent de la bibliothèque, pas de
  `strings/fr.json`.

Ce point est lu dans les sources de MapLibre Native le 24 décembre 2026
(`GeoJSONSource::Impl::getAttribution`, `MLNStyle.attributionInfosWithFontSize`), pas observé à
l'écran : les apps n'ont pas encore de carte.

## Choix

**Une seule ligne de crédit sur la carte, dessinée par l'app.**
- Son texte est l'`attribution` du paquet ouvert (`ResortSummary.attribution`), telle quelle.
- Tant qu'aucun paquet n'est ouvert, c'est `map.attribution` de `strings/fr.json` : à la
  vague 1, puis sur la carte de France avant le choix d'une station.
- Elle ouvre https://www.openstreetmap.org/copyright.
- Elle reste visible sur la carte sans aucun geste : jamais derrière un bouton.
- Plus large que l'écran, elle passe à la ligne : elle n'est jamais coupée.

**L'app coupe le crédit de MapLibre.** Sur le web, `attributionControl: false`, comme la
coquille le fait déjà. Sur iOS et Android, le bouton d'attribution et le logo sont cachés. Le
crédit du style ne s'affiche donc jamais dans une app.

**Le style garde son crédit.** Chaque source de `style/dist/` porte toujours `attribution` : la
page de revue (`style/review.html`), et tout outil bâti sur MapLibre GL JS qui charge le style
seul, l'affichent sans rien ajouter. Rien ne change dans `style/dist/`.

**Le format du paquet ne change pas.** Seule la description d'`attribution` est précisée dans le
schéma ; `format_version` reste 1.

## Raison

- La licence ODbL et les consignes d'OpenStreetMap demandent un crédit lisible sur la carte,
  sans geste. Une ligne toujours visible le garantit de la même façon sur les trois plateformes.
- MapLibre Native dit de ne pas cacher son bouton d'attribution sur une carte qui montre des
  données d'OpenStreetMap, et prévoit qu'une app le refasse elle-même. C'est ce que fait la
  ligne de l'app : le crédit est toujours visible, au lieu d'être derrière un bouton.
- Le logo de MapLibre n'est pas un crédit, et MapLibre ne demande pas de l'afficher : MapLibre
  GL JS ne le montre que si on le demande. Caché, la carte est la même sur les trois
  plateformes.
- Le paquet sait d'où viennent ses données. Quand une station aura d'autres sources, son crédit
  les nommera sans mise à jour de l'app.
- Un seul endroit dessine le crédit : les textes de la carte restent ceux de `strings/fr.json`
  et du paquet, jamais ceux d'une bibliothèque.

## Conséquences

- La [décision 0016](0016-style-de-carte.md) disait que MapLibre affiche le crédit et que l'app
  n'a rien à ajouter. C'est vrai pour la page de revue, pas pour les apps.
- Android et iOS dessinent la ligne dès la vague 1 (#32, #33), avec `map.attribution` ; le web
  le fait déjà. À la vague 2, les trois la remplissent avec le crédit du paquet ouvert
  ([feuille de route](../roadmap.md)).
- Paquet ouvert, `map.attribution` ne s'affiche plus. Le crédit d'une donnée encore à l'écran ne
  doit jamais disparaître à l'ouverture d'une station. La décision du J1 sur le fond de carte et
  le relief dira comment leurs crédits entrent dans cette ligne, une fois leurs licences
  vérifiées ([données](../donnees.md#lattribution)). Jamais dans une seconde ligne.
- `map.attribution.title` (« Sources de la carte ») n'est lue par aucune app et ne sert pas sur
  la carte. Elle reste pour le titre des sources dans l'écran « À propos ».
- Le commentaire de `style/style.mjs` dit encore que MapLibre montre le crédit sur la carte :
  le couloir design le corrige (#72).
