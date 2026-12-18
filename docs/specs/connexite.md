# Spec : la connexité du domaine

Jalon 0, couloir core. Contrat : `Resort.connectivity()` dans
[`contracts/schuss.udl`](../../contracts/schuss.udl), API version 1.

## But

Dire, pour chaque piste et chaque remontée, si un skieur qui la prend peut revenir à son départ
par les pistes et les remontées, en prenant au moins une remontée. Au jalon 0, c'est la mesure
de la qualité des données : une piste sans retour signale le plus souvent un trou dans OpenStreetMap ou une erreur du pipeline
(une liaison qui manque, un sens inversé). Plus tard, les itinéraires (J3) s'appuient sur le
même graphe.

Cette mesure ne dit pas, à elle seule, si le domaine est d'un seul tenant : un trou qui coupe le
domaine en deux îlots, chacun avec ses remontées, laisse toutes leurs pistes reliées. C'est le
rôle de `areas`, le nombre de ces îlots. Un domaine d'un seul tenant en a un ; plus d'un
signale un trou, ou des secteurs vraiment séparés, comme un jardin des neiges et son tapis au
pied des pistes.

## Le graphe

- Les sommets sont les nœuds du paquet (`nodes`).
- Seules les pistes de type `downhill` (descente) et `connection` (liaison) y entrent. Les autres
  types (fond, ski de rando, luge, snowpark, raquettes, aire de jeux) restent dans le paquet, hors
  du graphe : ils ne relient rien et ne comptent pas. La carte les montre à partir du jalon 4
  ([cadrage](../cadrage.md#fonctionnalités-par-jalon)).
- Chaque segment de ces pistes donne un arc de `from` à `to`, dans le sens où on le parcourt.
  Une descente descend ; une liaison peut monter un peu.
- Chaque remontée donne un arc de `from` (en bas) à `to` (en haut), et aussi de `to` à `from`
  si `allows_descent` est vrai.
- Les lieux (`pois`) n'en font pas partie.

## La règle

- Un **segment** est relié quand ses deux extrémités sont dans la même composante fortement
  connexe du graphe, et que cette composante contient une remontée reliée. Autrement dit : un
  skieur qui le parcourt peut revenir à son départ, en prenant au moins une remontée.
- Une **piste** est reliée quand tous ses segments le sont.
- Une **remontée** est reliée quand un skieur arrivé en haut peut revenir en bas : `from` et
  `to` sont dans la même composante.
- Un **îlot** est une composante qui contient une remontée reliée. `areas` les compte.

Le cœur ne calcule la connexité que d'un paquet qu'il a lu sans erreur : les identifiants y sont
uniques, chaque `from` et `to` nomme un nœud, et une remontée relie deux nœuds différents
(sinon, `Inconsistent`).

## Le résultat

| Champ | Type | Sens |
|---|---|---|
| `runs` | `u32` | Le nombre de pistes du graphe : descentes et liaisons |
| `connected_runs` | `u32` | Celles qui sont reliées |
| `lifts` | `u32` | Le nombre de remontées |
| `connected_lifts` | `u32` | Celles qui sont reliées |
| `areas` | `u32` | Le nombre d'îlots |
| `unconnected_runs` | `sequence<string>` | Les identifiants des pistes du graphe non reliées, triés selon leurs octets UTF-8 |
| `unconnected_lifts` | `sequence<string>` | De même pour les remontées |

`ResortSummary.runs` compte, lui, toutes les pistes du paquet, quel que soit leur type.

## Critères d'acceptation

1. Une piste dont un seul segment n'est pas relié n'est pas reliée.
2. Une boucle de descentes et de liaisons sans remontée n'est pas reliée, même si on peut la
   parcourir sans fin.
3. Une boucle de pistes qu'une remontée quitte sans retour n'est pas reliée : la remontée part
   de la boucle, mais rien ne ramène de son sommet.
4. Une remontée qui se descend (`allows_descent`) et qui est le seul chemin du retour rend la
   piste reliée ; sans `allows_descent`, la même piste ne l'est pas.
5. Un segment qui part et arrive au même nœud est relié exactement quand ce nœud est dans un
   îlot.
6. Une piste d'un autre type qu'une descente ou une liaison ne change rien au résultat, même
   quand elle referme une boucle.
7. Deux secteurs qui ont chacun leurs remontées, sans piste ni remontée de l'un à l'autre,
   donnent `areas` égal à 2, et leurs pistes restent reliées.
8. Un paquet sans piste du graphe ni remontée (du ski de fond seul, par exemple) donne des
   comptes à zéro, `areas` compris, et des listes vides.
9. Le résultat ne dépend pas de l'ordre des éléments dans le paquet.
10. Les listes sont triées octet par octet : `r-2`, `r.1`, `r10`, `r9`, `r_1`, dans cet ordre.
11. Une remontée qui se descend (`allows_descent`), seule, sans piste à ses bouts, est reliée et
    forme un îlot : elle ramène elle-même le skieur en bas.
12. La station de référence, [`fixtures/pralouvet-1850`](../../fixtures/pralouvet-1850/README.md),
    donne exactement son `expected/connectivity.json`. Elle tient un cas des critères 1, 2, 3, 4,
    6 et 7.
