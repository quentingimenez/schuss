# Spec : la connexité du domaine

Jalon 0, couloir core. Contrat : `Resort.connectivity()` dans
[`contracts/schuss.udl`](../../contracts/schuss.udl), API version 1.

## But

Mesurer la part d'un domaine qu'un skieur peut parcourir et d'où il peut revenir. Au jalon 0,
c'est la mesure de la qualité des données : une piste non reliée signale le plus souvent un trou
dans OpenStreetMap ou une erreur du pipeline. Plus tard, les itinéraires (J3) s'appuient sur le
même graphe.

## Le graphe

- Les sommets sont les nœuds du paquet (`nodes`).
- Seules les pistes de type `downhill` (descente) et `connection` (liaison) y entrent. Les autres
  types (fond, ski de rando, luge, snowpark, raquettes, aire de jeux) restent sur la carte, hors
  du graphe : ils ne relient rien et ne comptent pas.
- Chaque segment de ces pistes donne un arc de `from` à `to`, dans le sens où on le parcourt.
  Une descente descend ; une liaison peut monter un peu.
- Chaque remontée donne un arc de `from` (en bas) à `to` (en haut), et aussi de `to` à `from`
  si `allows_descent` est vrai.
- Les lieux (`pois`) n'en font pas partie.

## La règle

- Un **segment** est relié quand ses deux extrémités sont dans la même composante fortement
  connexe du graphe, et que cette composante contient au moins un arc de remontée. Autrement
  dit : un skieur qui le parcourt peut revenir à son départ, en prenant au moins une remontée.
- Une **piste** est reliée quand tous ses segments le sont.
- Une **remontée** est reliée quand un skieur arrivé en haut peut revenir en bas : `from` et
  `to` sont dans la même composante.

## Le résultat

`Connectivity` donne :
- `runs` : le nombre de pistes du graphe (descentes et liaisons), et `connected_runs` : celles
  qui sont reliées ;
- `lifts` et `connected_lifts`, de même pour les remontées ;
- `unconnected_runs` et `unconnected_lifts` : les identifiants de celles qui ne sont pas
  reliées, triés selon leurs octets UTF-8.

`ResortSummary.runs` compte, lui, toutes les pistes du paquet, quel que soit leur type.

## Critères d'acceptation

1. Une piste dont un seul segment n'est pas relié n'est pas reliée.
2. Une boucle de descentes et de liaisons sans remontée n'est pas reliée, même si on peut la
   parcourir sans fin.
3. Une remontée qui se descend (`allows_descent`) et qui est le seul chemin du retour rend la
   piste reliée ; sans `allows_descent`, la même piste ne l'est pas.
4. Une piste d'un autre type qu'une descente ou une liaison ne change rien au résultat, même
   quand elle referme une boucle.
5. Un paquet sans piste ni remontée donne des comptes à zéro et des listes vides.
6. Le résultat ne dépend pas de l'ordre des éléments dans le paquet.
7. Les listes sont triées octet par octet : `r-2`, `r.1`, `r10`, `r9`, `r_1`, dans cet ordre.
