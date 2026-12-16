# Val Cenis, la station test réelle

L'extrait du domaine skiable de Val Cenis (Savoie), tiré tel quel d'un export d'OpenSkiMap. C'est
la station test du jalon 0, choisie par l'utilisateur à partir de Termignon
([décision 0015](../../docs/decisions/0015-station-test-val-cenis.md)). Au contraire de
[Pralouvet 1850](../pralouvet-1850/README.md), rien n'y est écrit à la main, et aucune valeur
attendue ne l'accompagne : ce qu'on y mesure est un constat sur les données.

## Les fichiers

Trois collections GeoJSON, un objet par ligne, chacun copié octet pour octet de l'export :

| Fichier | Contenu | Objets |
|---|---|---|
| `ski_areas.geojson` | Le domaine `de350ad7968df87ff7ca6ef38f27963ca0c2ec2a`, « Val Cenis » | 1 |
| `runs.geojson` | Les pistes qui le nomment dans leurs `skiAreas` | 156 |
| `lifts.geojson` | Les remontées qui le nomment dans leurs `skiAreas` | 32 |

Le domaine vient du chemin OpenStreetMap `way/332881926` (Wikidata `Q2920718`). L'identifiant
d'OpenSkiMap est une empreinte de l'objet : il change dès que l'objet change, et un nouvel export
peut donc en donner un autre.

## La source

| Export | Modifié le (`Last-Modified`) | SHA-256 |
|---|---|---|
| `https://tiles.openskimap.org/geojson/ski_areas.geojson` | 16 décembre 2026, 00:29:52 UTC | `7789d71a441277f8370bb0b91de1b38e1523b363b44f203689f6c71f6e73d48f` |
| `https://tiles.openskimap.org/geojson/runs.geojson` | 16 décembre 2026, 00:29:55 UTC | `62cd67963e4ac5eb84ffea94962882a521d824324404a135276c42cd74908d29` |
| `https://tiles.openskimap.org/geojson/lifts.geojson` | 16 décembre 2026, 00:29:52 UTC | `b8fc5596bba935516bf77cbb5e590f71cc6023e1c18be13658ddddf08f5eda81` |

Téléchargés le 16 décembre 2026 à 18:48 UTC. Pour refaire l'extrait, avec les trois exports dans
un même dossier :

```
node scripts/ci/ski-area.mjs <dossier des exports> de350ad7968df87ff7ca6ef38f27963ca0c2ec2a fixtures/val-cenis
```

Les mêmes exports redonnent les mêmes octets. Un export plus récent donne un autre extrait : il ne
remplace celui-ci que par une PR de l'orchestrateur, qui refait aussi les sorties dorées du
pipeline qui en dépendent.

## La licence

Les données viennent d'OpenStreetMap, par OpenSkiMap : elles sont sous
[ODbL](https://opendatacommons.org/licenses/odbl/), avec l'attribution
**© OpenStreetMap contributors, OpenSkiMap**
([sources des données](../../docs/donnees.md#lattribution)).

## Les vérifications

`scripts/tests/val-cenis.test.mjs`, dans l'étape `repo-tests` de `cargo xtask verify` et de la
CI :
- chaque fichier est une collection que l'extraction redonne octet pour octet ;
- le domaine est celui que nomme ce README, seul dans son fichier ;
- chaque piste et chaque remontée nomme ce domaine ;
- les nombres d'objets sont ceux du tableau.
