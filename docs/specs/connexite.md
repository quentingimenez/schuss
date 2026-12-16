# Spec : la connexité du domaine

Jalon 0, couloir core. Contrat : `Resort.connectivity()` dans
[`contracts/schuss.udl`](../../contracts/schuss.udl), version 0.1.0.

## But

Mesurer la part d'un domaine qu'un skieur peut parcourir et d'où il peut revenir. Au jalon 0,
c'est la mesure de la qualité des données : une piste non reliée signale le plus souvent un trou
dans OpenStreetMap ou une erreur du pipeline. Plus tard, les itinéraires (J3) s'appuient sur le
même graphe.

## Le graphe

- Les sommets sont les nœuds du paquet (`nodes`).
- Chaque segment de piste donne un arc de `from` à `to`.
- Chaque remontée donne un arc de `from` (en bas) à `to` (en haut). Si `allows_descent` est
  vrai, elle donne aussi un arc de `to` à `from`.
- Les lieux (`pois`) ne font pas partie du graphe.

## La règle

- Un **segment de piste** est relié quand un skieur qui le descend peut revenir à son départ en
  enchaînant pistes et remontées, avec au moins une remontée. Autrement dit : ses deux extrémités
  sont dans la même composante fortement connexe, et cette composante contient au moins un arc de
  remontée.
- Une **piste** est reliée quand tous ses segments le sont.
- Une **remontée** est reliée quand son arc de `from` à `to` l'est, selon la même règle.
- Toutes les pistes comptent, quel que soit leur type (`kind`).

## Le résultat

`Connectivity` donne le nombre de pistes et de remontées, le nombre de celles qui sont reliées,
et les identifiants de celles qui ne le sont pas, triés.

## Critères d'acceptation

1. Sur [Pralouvet 1850](../../fixtures/pralouvet-1850/README.md), le résultat est exactement
   [`expected/connectivity.json`](../../fixtures/pralouvet-1850/expected/connectivity.json) :
   6 pistes reliées sur 7 (La Sauvage finit en cul-de-sac), 3 remontées sur 4 (le tapis des
   Oursons ne mène à aucune piste).
2. Une piste dont un seul segment n'est pas relié n'est pas reliée.
3. Une boucle de pistes sans remontée (possible avec une liaison qui remonte) n'est pas reliée.
4. Une remontée qui se descend (`allows_descent`) et qui est le seul chemin du retour rend la
   piste reliée ; sans `allows_descent`, la même piste ne l'est pas.
5. Un paquet sans piste ni remontée donne des comptes à zéro et des listes vides.
6. Le résultat ne dépend pas de l'ordre des éléments dans le paquet.
