# Données

D'où viennent les données de Schuss, sous quelle licence, et comment on les cite. Les lignes
marquées « à vérifier au J0 » ne sont pas encore confirmées : la licence ou les conditions
doivent être lues à la source avant la première publication d'un paquet.

## Les sources

| Donnée | Source | Licence ou conditions | Usage dans Schuss |
|---|---|---|---|
| Pistes, remontées, domaines | [OpenSkiMap](https://openskimap.org), un traitement d'OpenStreetMap ([page du wiki](https://wiki.openstreetmap.org/wiki/OpenSkiMap)) | ODbL, car dérivé d'OpenStreetMap | Le cœur des paquets de station, filtré sur la France |
| Points d'intérêt | Extrait France d'OpenStreetMap chez [Geofabrik](https://download.geofabrik.de/europe/france.html) | [ODbL](https://opendatacommons.org/licenses/odbl/) | Restaurants, refuges, toilettes, secours, caisses, location, écoles, parkings, points de vue… filtrés par tags autour des domaines |
| Remontées (recoupement) | Le catalogue CAIRN du STRMTG, référencé dans OSM par la clé [`ref:FR:CAIRN`](https://wiki.openstreetmap.org/wiki/FR:Key:ref:FR:CAIRN) | À vérifier au J0 | Vérifier le type et l'existence des remontées |
| Fond de carte | [Protomaps](https://protomaps.com), extrait France en PMTiles | ODbL pour les données OSM ; conditions de l'outil à vérifier au J0 | Les tuiles vectorielles sous les pistes |
| Relief (ombrage, courbes, pente) | Le MNT de l'IGN (RGE ALTI) ou Copernicus DEM | À vérifier au J0, avec la mention exigée par chacune | L'ombrage, les courbes de niveau et, au J4, la pente du terrain |
| Météo, neige estimée | [Open-Meteo](https://open-meteo.com), sans clé | Gratuit pour un usage non commercial, avec attribution ; à vérifier au J0 | Météo, isotherme 0 °C, vent en altitude, neige estimée à l'altitude du sommet |
| Bulletin d'avalanche (BRA) | Météo-France, par son API ([description du format](https://donneespubliques.meteofrance.fr/client/document/descriptif_bulletinrisqueavalanche_formatxml_20231026_309.pdf)) | Données publiques Météo-France ; conditions d'usage à vérifier au J0 | Une tâche GitHub Actions quotidienne publie un JSON statique par massif. La clé vit seulement dans les secrets GitHub |

## Ce qui n'existe pas

Aucune donnée ouverte ne donne en temps réel l'ouverture des pistes et des remontées, ni les
temps d'attente. Les sites des stations l'affichent, mais sans API documentée. C'est hors
périmètre ; plus tard, ce sera un partenariat ou des signalements faits par les utilisateurs.

## L'attribution

- Dans les trois apps, sur la carte et dans l'écran « À propos » :
  **© OpenStreetMap contributors, OpenSkiMap**, avec un lien vers
  [la page de copyright d'OpenStreetMap](https://www.openstreetmap.org/copyright).
- Sur la carte, c'est une seule ligne, que l'app dessine : le crédit du paquet ouvert, sinon
  `map.attribution` ([décision 0020](decisions/0020-credit-de-la-carte.md)).
- Les mentions exigées par le relief, la météo et le fond de carte s'ajoutent une fois leurs
  licences vérifiées au J0. Celles de ce que la carte montre entrent dans cette même ligne,
  jamais dans une seconde.
- Les paquets de station sont des bases de données dérivées : ils sont publiés sous ODbL, chacun
  avec son crédit (`attribution`), qui nomme ses sources.

## Les paquets de station

- Le pipeline (`pipeline/`) produit un paquet par station et un index des stations. Leur format
  est fixé par `contracts/bundle.schema.json`.
- Un paquet contient le domaine, les pistes, les remontées, les nœuds du graphe, les lieux et
  les tuiles de la station (PMTiles).
- Budget : moins de 30 Mo par paquet ([vérification](verification.md)).
- Les paquets et le fond de carte sont hébergés sur Cloudflare R2.

## La vie privée (RGPD)

- Les traces et les positions restent sur le téléphone. Aucun serveur ne les reçoit avant le J5.
- Au J5, le partage avec les amis est volontaire et éphémère : la position n'est gardée que le
  temps du partage. Le serveur est hébergé dans l'UE.
- Une trace ne devient une fixture de test qu'anonymisée, et avec l'accord de son auteur.
