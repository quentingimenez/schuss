# Les contrats

La seule source de vérité entre les couloirs. Seul l'orchestrateur les change : il écrit une
note dans [`docs/decisions/`](../docs/decisions/), monte la version ici et met à jour les
fixtures dans la même PR. Un couloir qui a besoin d'un changement le demande dans son rapport
de fin.

| Contrat | Version | Ce qu'il fixe | Écrit par | Lu par |
|---|---|---|---|---|
| [`bundle.schema.json`](bundle.schema.json) | 0.1.0 | Le paquet d'une station (JSON Schema 2020-12) | pipeline | core |
| [`schuss.udl`](schuss.udl) | 0.1.0 | L'API du cœur pour Swift, Kotlin et le web (UniFFI) | core | ffi, ios, android, web |
| [`../strings/fr.json`](../strings/fr.json) | — | Les textes de l'app | orchestrateur | ios, android, web |

À venir : l'index des stations (J1, avec la recherche), `api.openapi.yaml` (J5).

## Les règles du format

- Les versions suivent semver. Tant que la majeure est 0, un changement peut casser les
  lecteurs : la PR qui le fait met à jour la fixture, le cœur et le pipeline ensemble.
- Le paquet porte `format_version` (la majeure). Un lecteur refuse une version qu'il ne connaît
  pas (`BundleError::UnsupportedVersion`).
- Rien n'est propre à la France ([décision 0005](../docs/decisions/0005-le-monde-apres-la-v1.md)) :
  pays en ISO 3166-1, coordonnées WGS 84, unités SI, difficulté lue selon la convention du pays,
  numéro d'urgence et fuseau horaire dans le paquet.
- Les textes : une clé en minuscules, en segments séparés par des points ; une valeur au
  tutoiement, courte ; les variables entre accolades (`{resort}`).

## Les vérifications

`scripts/tests/contracts.test.mjs`, lancé par `npm run test:repo` (étape `repo-tests` de
`cargo xtask verify` et de la CI) :
- le schéma du paquet est valide, et la station de référence le respecte ;
- la station de référence est cohérente : identifiants uniques, nœuds existants, lignes qui
  partent et arrivent sur leurs nœuds, pistes qui descendent, remontées qui montent, emprise qui
  contient tout ;
- le schéma refuse ce qu'il doit refuser ;
- les textes suivent les règles ci-dessus.

La compilation de `schuss.udl` par UniFFI se vérifie dans le couloir ffi.
