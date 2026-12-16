# 0005 : le monde entier après la v1

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

La v1 couvre la France entière ([cadrage](../cadrage.md)). Une fois la v1 terminée, Schuss
s'étendra au monde entier.

## Choix

La v1 reste limitée à la France : rien du monde entier n'est construit avant. En revanche, dès le
jalon 0, ni les contrats ni le code ne supposent la France. Ainsi, l'extension ajoute des données
et des traductions sans changer les formats.

- **Paquet d'une station** : il porte le code ISO 3166-1 de son pays, son fuseau horaire et des
  coordonnées WGS 84. Aucun champ n'est propre à la France.
- **Difficulté des pistes** : chaque piste porte la difficulté d'OpenStreetMap (`novice`,
  `easy`, `intermediate`, `advanced`, `expert`, `freeride`, `extreme`), et la station porte la
  convention de son pays. La convention européenne (vert, bleu, rouge, noir) est la première ;
  la nord-américaine (cercle vert, carré bleu, losange noir, double losange) et la japonaise
  viendront avec l'extension. Le pictogramme reste lié à la couleur, comme le veut l'identité.
- **Numéro d'urgence** : c'est une donnée du pays dans le paquet. En France, c'est le 112.
- **Textes** : ils passent tous par `strings/<langue>.json`, en commençant par `fr`. Aucun texte
  n'est écrit en dur dans les apps.
- **Unités** : le cœur calcule en unités SI (mètres, secondes). L'affichage en km/h ou en mph
  est un réglage des apps.
- **Sources propres à la France** (catalogue CAIRN, relief IGN, bulletin d'avalanche de
  Météo-France) : chacune est un fournisseur du pipeline, choisi par pays. OpenSkiMap et
  OpenStreetMap couvrent déjà le monde.

## Conséquences

- Les contrats suivent ces règles, et leurs tests le vérifient. Le paquet de base du corpus
  du format ([`fixtures/minimal/`](../../fixtures/minimal/README.md)) est une station imaginaire
  d'Argentine : à l'ouest de Greenwich, au sud de l'équateur, avec le 911. Ses cas valides
  couvrent les trois conventions de difficulté, plusieurs pays, numéros d'urgence et fuseaux.
- L'extension demandera une recherche des sources de chaque pays (licences, relief, bulletins
  d'avalanche), à faire après la v1.
- Un domaine à cheval sur deux pays (les Portes du Soleil, la Voie lactée) a dans son paquet un
  seul pays, un seul numéro d'urgence et une seule convention : ceux de la station qui donne son
  nom au paquet. En Europe, le 112 et la convention européenne valent des deux côtés. Hors
  d'Europe, la question se reposera avec les premiers domaines concernés.
