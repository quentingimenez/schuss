# Les contrats

La seule source de vérité entre les couloirs. Seul l'orchestrateur les change : il écrit une
note dans [`docs/decisions/`](../docs/decisions/), monte la version ici et met à jour les
fixtures dans la même PR. Un couloir qui a besoin d'un changement le demande dans son rapport
de fin.

| Contrat | Version | Ce qu'il fixe | Écrit par | Lu par |
|---|---|---|---|---|
| [`bundle.schema.json`](bundle.schema.json) | format 1 | Le paquet d'une station (JSON Schema 2020-12) | pipeline | core |

À venir : l'API du cœur (`schuss.udl`) et les textes de l'app (`strings/fr.json`), puis l'index
des stations (J1, avec la recherche) et `api.openapi.yaml` (J5).

## Le paquet d'une station

### La version

- `format_version` monte d'un à chaque changement qu'un lecteur de la version d'avant
  refuserait, ajouts compris : le schéma est fermé, un champ ou une valeur d'énumération inconnus
  le font refuser. La PR qui la monte change ensemble le schéma, les fixtures, le cœur et le
  pipeline.
- Une app qui reçoit une version qu'elle ne lit pas demande à être mise à jour ; elle ne
  retélécharge pas le paquet. Le serveur des paquets (J1) garde chaque version que des apps
  encore installées lisent.

### L'ordre de lecture

Le cœur (`open_bundle`) lit un fichier dans cet ordre, et s'arrête à la première erreur :
1. Le texte est du JSON, sans clé en double dans un objet, et c'est un objet dont `format` vaut
   `schuss.bundle`. Sinon : `Malformed`.
2. `format_version` est un entier de 0 à 4 294 967 295. Sinon : `Malformed`.
3. `format_version` est la version que le cœur lit. Sinon : `UnsupportedVersion`, avec la version
   trouvée, quel que soit le reste du fichier.
4. Le paquet suit le schéma. Sinon : `Malformed`.
5. Il suit les règles entre champs ci-dessous. Sinon : `Inconsistent`.

### Les règles entre champs

Le schéma ne sait pas les dire. Le cœur les vérifie, et le pipeline relit chaque paquet par le
cœur avant de le publier.
- Les identifiants sont uniques dans chaque liste : `nodes`, `runs`, `lifts`, `pois`.
- Chaque `from` et `to` d'un segment ou d'une remontée, et le `node` d'un lieu quand il n'est pas
  `null`, nomment un nœud du paquet.
- La ligne d'un segment ou d'une remontée commence exactement à la position `[lon, lat, ele]` de
  son `from` et finit exactement à celle de son `to` : mêmes nombres, `null` compris.
- Une remontée relie deux nœuds différents.
- `bbox` : ouest ≤ est, sud ≤ nord, et il contient chaque nœud, chaque position de ligne et
  chaque lieu.
- `tiles` : `min_zoom` ≤ `max_zoom`.

### Les autres règles

- Chaque propriété est toujours présente, `null` quand la source ne la donne pas.
- Rien n'est propre à la France ([décision 0005](../docs/decisions/0005-le-monde-apres-la-v1.md)) :
  pays en ISO 3166-1, coordonnées WGS 84, unités SI, difficulté lue selon la convention du pays,
  numéro d'urgence et fuseau horaire dans le paquet.
- Un identifiant tient en 128 caractères : des minuscules et des chiffres, séparés par un seul
  `.`, `_`, `:` ou `-`. Il peut donc servir de nom de fichier.
- `website` est en http ou en https : les apps l'affichent comme un lien.

## Les vérifications

Elles tournent dans `npm run test:repo`, l'étape `repo-tests` de `cargo xtask verify` et de la
CI.
- Le corpus du format ([`fixtures/minimal/`](../fixtures/minimal/README.md)) : le lecteur de
  référence des tests (`scripts/tests/lib/bundle.mjs`) lit chaque cas comme il l'annonce
  (`scripts/tests/bundle-format.test.mjs`). Le cœur lit le même fichier et doit trouver les
  mêmes résultats.
- La mutation du schéma (`scripts/tests/bundle-schema-mutation.test.mjs`) : chaque contrainte
  du schéma est retirée à son tour, et un cas du corpus doit alors changer de verdict. Un mutant
  équivalent se justifie dans ce test et dans [`docs/verification.md`](../docs/verification.md).
