# 0015 : Val Cenis, la station test réelle

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

Le jalon 0 demande que le pipeline produise le paquet d'une station test, réelle, que
l'utilisateur connaît sur le terrain ([cadrage](../cadrage.md#points-ouverts-avant-le-jalon-0),
[feuille de route](../roadmap.md#j0--fondations-et-essais-des-risques)). C'était le dernier point
ouvert du cadrage. La station de référence, Pralouvet 1850
([`fixtures/pralouvet-1850`](../../fixtures/pralouvet-1850/README.md)), reste imaginaire : elle est
écrite à la main pour tenir chaque cas de la connexité, pas pour ressembler à une vraie station.

## Choix

L'utilisateur a choisi **Termignon (73500 Val-Cenis, Savoie)** le 16 décembre 2026. La station
test est donc le domaine skiable d'OpenSkiMap dont fait partie Termignon : Val Cenis. Son
identifiant OpenSkiMap est noté dans le README de l'extrait, une fois lu dans l'export.

- **L'extrait** : `fixtures/val-cenis/`, écrit par l'orchestrateur. Il contient les pistes, les
  remontées et le domaine de Val Cenis, tirés d'un export daté d'OpenSkiMap, tels quels. Son
  README donne :
  - la date de l'export et l'empreinte SHA-256 de chaque fichier source ;
  - la commande qui refait l'extrait (`scripts/ci/ski-area.mjs`) ;
  - la licence ODbL et l'attribution de [`docs/donnees.md`](../donnees.md#lattribution).
- **Le paquet** : le pipeline le fabrique à partir de cet extrait (vague 1), et le cœur le relit.
  C'est le critère de sortie « le pipeline produit le paquet de la station test ».
- **La connexité** est mesurée sur ce paquet : c'est le critère « on mesure la connexité du
  graphe ». Le chiffre est un constat sur les données d'OpenStreetMap, pas une valeur à
  atteindre. Une piste sans retour est relevée : erreur du pipeline (elle se corrige) ou trou dans
  OpenStreetMap (il se signale).
- **Pas de valeurs attendues écrites à la main** pour Val Cenis, au contraire de Pralouvet. Les
  tests du pipeline y vérifient ce qui doit tenir sur toute vraie station : le cœur relit le
  paquet, la sortie est déterministe, chaque piste et chaque remontée de l'extrait s'y retrouve ou
  a une raison d'en être écartée. La sortie dorée du pipeline (`pipeline/tests/data/`) se relit
  dans la PR qui la crée.
- **Les lieux** (restaurants, secours, caisses…) viennent d'OpenStreetMap autour du domaine. Leur
  extrait suit les mêmes règles, dans le même dossier, quand le pipeline les lit (J1).

## Conséquences

- La vague 1 du pipeline part de cet extrait ; sa fiche le donne comme entrée.
- L'extrait ne se rafraîchit que par une PR de l'orchestrateur, qui refait aussi les sorties
  dorées du pipeline qui en dépendent.
- Les essais sur le terrain (GPS écran verrouillé, baromètre, carte hors-ligne) peuvent se faire
  à Termignon, avec le paquet de la station test.
- Rien dans le code ne nomme Val Cenis ni la France
  ([décision 0005](0005-le-monde-apres-la-v1.md)) : la station test est une donnée, pas un cas à
  part.
