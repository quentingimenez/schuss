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

Une app qui laisserait MapLibre afficher le crédit du style, et qui dessinerait aussi celui du
paquet, le montrerait deux fois. Sur iOS et Android, le bouton d'attribution de MapLibre Native
ouvre en plus une fenêtre dont le titre et les boutons viennent de la bibliothèque, pas de
`strings/fr.json`.

## Choix

**Une seule ligne de crédit sur la carte, dessinée par l'app.**
- Son texte est l'`attribution` du paquet ouvert (`ResortSummary.attribution`), telle quelle.
- Tant qu'aucun paquet n'est ouvert, c'est `map.attribution` de `strings/fr.json` : à la
  vague 1, puis sur la carte de France avant le choix d'une station.
- Elle ouvre https://www.openstreetmap.org/copyright.
- Elle reste visible sur la carte sans aucun geste : jamais derrière un bouton.

**L'app coupe le crédit de MapLibre.** Sur le web, `attributionControl: false`, comme la
coquille le fait déjà. Sur iOS et Android, le bouton d'attribution et le logo sont cachés. Le
crédit du style ne s'affiche donc jamais dans une app.

**Le style garde son crédit.** Chaque source de `style/dist/` porte toujours `attribution` : la
page de revue (`style/review.html`), et tout outil qui charge le style seul, l'affichent sans
rien ajouter. Rien ne change dans `style/`.

**Le format du paquet ne change pas.** Seule la description d'`attribution` est précisée dans le
schéma ; `format_version` reste 1.

## Raison

- La licence ODbL et les consignes d'OpenStreetMap demandent un crédit lisible sur la carte. Une
  ligne toujours visible le garantit de la même façon sur les trois plateformes.
- Le paquet sait d'où viennent ses données. Quand une station aura d'autres sources (relief,
  fond de plan), son crédit les nommera sans mise à jour de l'app.
- Un seul endroit dessine le crédit : les textes de la carte restent ceux de `strings/fr.json`
  et du paquet, jamais ceux d'une bibliothèque.

## Conséquences

- La [décision 0016](0016-style-de-carte.md) disait que MapLibre affiche le crédit et que l'app
  n'a rien à ajouter. C'est vrai pour la page de revue, plus pour les apps.
- Android et iOS dessinent la ligne dès la vague 1 (#32, #33), avec `map.attribution` ; le web
  le fait déjà. À la vague 2, les trois la remplissent avec le crédit du paquet ouvert.
- Les crédits du relief, de la météo et du fond de plan, une fois leurs licences vérifiées
  ([données](../donnees.md#lattribution)), entrent dans l'`attribution` du paquet ou dans
  `map.attribution`, jamais dans une seconde ligne.
