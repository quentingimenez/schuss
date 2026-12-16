# Cerro Chico, le paquet minimal

Une station **imaginaire** d'Argentine : une remontée, une piste, un lieu et ses tuiles
hors-ligne. C'est le plus petit paquet qui remplit chaque champ du
[format](../../contracts/bundle.schema.json), et la base du corpus de cas ci-dessous.

Elle est hors de France exprès ([décision 0005](../../docs/decisions/0005-le-monde-apres-la-v1.md)) :
à l'ouest de Greenwich, au sud de l'équateur, avec le 911 et un fuseau en trois parties. Son
sommet n'a pas d'altitude connue (`null`).

## Le corpus `cases.json`

Chaque cas est le paquet minimal avec un seul changement. Le cœur (`open_bundle`) doit rendre
le résultat attendu, comme le lecteur de référence des tests
(`scripts/tests/lib/bundle.mjs`) ; l'ordre de lecture est dans le
[README des contrats](../../contracts/README.md#lordre-de-lecture).

| Clé | Un cas | Résultat attendu |
|---|---|---|
| `valid` | un pointeur JSON et une valeur, mise à cette place | le paquet se lit |
| `malformed` | un pointeur JSON et une valeur, mise à cette place | `Malformed` |
| `required` | un objet et une de ses clés, retirée | `Malformed` |
| `closed` | un objet, auquel s'ajoute la clé `unknown` | `Malformed` |
| `malformed_documents` | le texte entier du fichier | `Malformed` |
| `unsupported_versions` | un texte, ou un patch du paquet, et la version trouvée | `UnsupportedVersion(found)` |
| `inconsistent` | un patch du paquet, nommé | `Inconsistent` |
| `valid_patches` | un patch du paquet, nommé | le paquet se lit |

Les pointeurs suivent la RFC 6901 (`""` est le document entier). Les patchs suivent la RFC 6902,
avec trois opérations : `add`, `remove` et `replace`.
