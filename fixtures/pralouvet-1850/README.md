# Pralouvet 1850, la station de référence

Une station **imaginaire** des Alpes françaises. Elle reprend le nom de la station des
maquettes de [`docs/identite.md`](../../docs/identite.md), pas son plan. Elle est assez petite
pour se lire d'un coup d'œil, et chacune de ses parties tient un cas de la
[spec de la connexité](../../docs/specs/connexite.md). Tous les couloirs se testent contre elle.

Elle est en France, mais rien dans ses fichiers ne le suppose
([décision 0005](../../docs/decisions/0005-le-monde-apres-la-v1.md)) : le pays, le fuseau, le
112 et la convention européenne sont des champs comme les autres.

## Les fichiers

- `bundle.json` : le paquet, au format 1. Il n'a pas de site (`website` à `null`) ni de tuiles
  (`tiles` à `null`), et il a un lieu de chaque type.
- `expected/summary.json` : ce que `Resort.summary()` rend pour ce paquet.
- `expected/connectivity.json` : ce que `Resort.connectivity()` rend, écrit à la main à partir
  du tableau ci-dessous.

Les deux fichiers attendus ont les champs de l'[API du cœur](../../contracts/schuss.udl), dans son
ordre et en snake_case. Une valeur d'énumération s'écrit comme dans le paquet (`europe`), et la
bbox comme un objet (`west`, `south`, `east`, `north`). Le cœur doit rendre exactement ces
valeurs.

## Les parties de la station

| Partie | Pistes et remontées | Connexité attendue |
|---|---|---|
| Le domaine principal | Télécabine A (qui se descend) et télésiège B ; Le Chemin des Bergers, Les Choucas, La Combe, Le Mur du Loup (deux segments), la Liaison du Plan, seul chemin vers B | Tout est relié |
| La Sauvage, dans le domaine principal | Un itinéraire hors-piste en trois segments : du bas de La Combe à la Jonction, puis au Hameau des Granges, et une variante de la Jonction au Front de neige | Pas reliée : le deuxième segment finit en cul-de-sac (critère 1) |
| Le Plateau des Lacs | La Boucle et sa liaison qui remonte de 20 m ; La Traversée, qui y descend du Plan du Loup ; un fil-neige qui part du bas de la boucle | Rien n'est relié : aucune remontée ne ramène dans la boucle (critère 2), et le fil-neige n'a pas de retour (critère 3) |
| Les Bois | Télésiège D (qui se descend), téléski E, la piste Sous-Bois | Reliés, mais seulement par la descente de D (critère 4). Aucune piste ni remontée ne va des Bois au domaine principal, ni l'inverse (critère 7) |
| La Piste des Lacs | Du ski de fond, des Granges au Front de neige | Hors du graphe. Comptée, elle relierait La Sauvage (critère 6) |
| Les Marmottons | Un téléski et sa piste verte, au pied des pistes | Reliés, en un îlot à part |
| Le Raccord des Marmottons, le téléski des Louveteaux | Une liaison et un téléski à sens unique, des Marmottons vers le domaine principal | Pas reliés : ils vont d'un îlot à un autre |
| Les Oursons | Un tapis qui part du Front de neige, sans piste à son sommet | Pas relié : il quitte le domaine principal pour un cul-de-sac |

Le raccord, le téléski des Louveteaux, le tapis, La Traversée, la Liaison du Plan et la variante
de La Sauvage sont là pour qu'un cœur qui lirait mal la spec se trompe sur cette station. Le test
essaie quinze lectures fausses, chacune à une règle de la spec : aucune ne donne la connexité
attendue.

Le critère 10 ne s'y voit qu'en partie : le paquet ne range pas les pistes non reliées dans
l'ordre de la liste attendue, mais aucun identifiant ne sépare l'ordre des octets d'un autre tri.
Les critères 5, 8, 9 et 11 ne se montrent pas ici. Le cœur les teste sur ses propres petits
graphes, et le 10 sur des identifiants comme `r-2` et `r.1`.

## Les vérifications

`scripts/tests/pralouvet.test.mjs`, dans l'étape `repo-tests` de `cargo xtask verify` et de la
CI :
- le lecteur de référence lit les octets du paquet sans erreur ;
- le résumé attendu a les champs de l'API et les valeurs du paquet ;
- la connexité attendue, écrite à la main, est celle que le test recalcule à partir de la spec,
  avec son propre calcul des composantes fortement connexes ;
- quinze lectures fausses de la spec, chacune à une règle de la bonne, ne la donnent pas ;
- la station garde un cas de chaque critère du tableau ;
- les remontées montent, les descentes ne montent jamais, une liaison monte de 30 m au plus, et
  chaque piste est plus raide, sur sa longueur, que toutes celles de la difficulté du dessous ;
- elle a un lieu de chaque type.

Le paquet se modifie à la main. Chaque ligne commence et finit exactement sur ses nœuds, et la
bbox contient tout : le lecteur de référence refuse le paquet sinon.
