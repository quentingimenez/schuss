# Pralouvet 1850, la station de référence

Une station **imaginaire**, dessinée à la main pour les tests de tous les couloirs. Elle est
petite, mais elle contient chaque cas que le cœur et les apps doivent savoir traiter. Ce n'est
pas une fixture dorée : elle suit la version 0 du format et peut encore changer, par
l'orchestrateur seulement.

| Fichier | Contenu |
|---|---|
| `bundle.json` | Le paquet de la station ([format](../../contracts/bundle.schema.json)) |
| `expected/summary.json` | Ce que `Resort.summary()` doit rendre |
| `expected/connectivity.json` | Ce que `Resort.connectivity()` doit rendre ([spec](../../docs/specs/connexite.md)) |

## Le graphe

Les pistes descendent, les remontées montent. Altitudes en mètres.

| De | À | Par |
|---|---|---|
| Front de neige, 1850 | Plan du Loup, 2280 | A, télécabine du Pralouvet (se descend aussi) |
| Plan du Loup | Combe, 2150 | Les Choucas, n° 3, bleue |
| Combe | Crête des Louves, 2600 | B, télésiège de la Crête |
| Crête des Louves | Combe | La Combe, n° 7, rouge |
| Crête des Louves | Jonction du Loup, 2100 | Le Mur du Loup, n° 12, noire (1er segment) |
| Jonction du Loup | Front de neige | Le Mur du Loup (2e segment) |
| Plan du Loup | Front de neige | Le Chemin des Bergers, n° 1, verte |
| Plan du Loup | Jonction du Loup | une liaison sans nom |
| Jonction du Loup | Hameau des Granges, 1900 | La Sauvage, n° 14, freeride (cul-de-sac) |
| Marmottons bas, 1855 | Marmottons haut, 1945 | téléski des Marmottons |
| Marmottons haut | Marmottons bas | Les Marmottons, n° 2, verte |
| Oursons bas, 1851 | Oursons haut, 1862 | tapis des Oursons (aucune piste en haut) |

## Les cas couverts

- Les quatre couleurs de l'échelle européenne, plus `freeride` et une liaison sans nom, sans
  numéro et sans difficulté.
- Une piste en deux segments enchaînés (Le Mur du Loup). Un nœud d'où partent trois pistes
  (Plan du Loup), et un autre où deux segments arrivent et deux repartent (Jonction du Loup).
- Une télécabine qu'on peut aussi descendre (`allows_descent`), un télésiège à bulle chauffé,
  un téléski, un tapis.
- Une piste qui finit en cul-de-sac (La Sauvage) et une remontée qui ne mène à aucune piste (le
  tapis des Oursons) : ce sont les deux éléments non reliés de la connexité.
- Une boucle séparée du domaine principal (les Marmottons), reliée parce qu'elle a sa remontée.
- Les 14 types de lieux, dont certains sans nœud du graphe (`node` à `null`) ou sans nom.
- Des champs inconnus (`null`) : nom de nœud, horaires, nombre de places, bulle.
