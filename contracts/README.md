# Les contrats

La seule source de vérité entre les couloirs. Seul l'orchestrateur les change : il écrit une
note dans [`docs/decisions/`](../docs/decisions/), monte la version ici et met à jour les
fixtures dans la même PR. Un couloir qui a besoin d'un changement le demande dans son rapport
de fin.

| Contrat | Version | Ce qu'il fixe | Écrit par | Lu par |
|---|---|---|---|---|
| [`bundle.schema.json`](bundle.schema.json) | format 1 | Le paquet d'une station (JSON Schema 2020-12) | pipeline | core |
| [`schuss.udl`](schuss.udl) | API 1 | Ce que le cœur expose à Swift, Kotlin et au web (UniFFI) | core, ffi | ios, android, web |
| [`strings/fr.json`](../strings/fr.json) | — | Les textes des trois apps | orchestrateur | ios, android, web |

À venir : l'index des stations (J1, avec la recherche) et `api.openapi.yaml` (J5).

## Le paquet d'une station

### La version

- `format_version` monte d'un à chaque changement qu'un lecteur de la version d'avant
  refuserait, ajouts compris : le schéma est fermé, un champ ou une valeur d'énumération inconnus
  le font refuser. La PR qui la monte change ensemble le schéma, les fixtures, le cœur et le
  pipeline.
- Le serveur des paquets (J1) garde chaque version que des apps encore installées lisent : une
  app ne reçoit donc jamais une version plus ancienne que la sienne. Une app qui reçoit une
  version plus récente demande à être mise à jour, sans retélécharger le paquet.

### L'ordre de lecture

Le cœur (`open_bundle`) lit les octets d'un fichier dans cet ordre, et s'arrête à la première
erreur :
1. Les octets sont du JSON (RFC 8259) en UTF-8 valide, sans BOM, avec en plus :
   - aucune clé deux fois dans un même objet, à quelque profondeur que ce soit, même écrite
     avec un échappement (`"\u0069d"` est `"id"`) ;
   - aucune moitié de paire de substitution seule dans une chaîne (`"\ud800"`) ;
   - chaque nombre fini en double précision (`1e400` est refusé) ;
   - au plus 64 tableaux et objets imbriqués, la racine comprise.

   Ces octets sont un objet dont `format` vaut `schuss.bundle`. Sinon : `Malformed`.
2. `format_version` est un entier de 0 à 4 294 967 295, écrit en chiffres seuls. Sinon :
   `Malformed`.
3. `format_version` est la version que le cœur lit. Sinon : `UnsupportedVersion`, avec la version
   trouvée, quel que soit le reste du fichier.
4. Le paquet suit le schéma (ci-dessous pour les nombres et les formats). Sinon : `Malformed`.
5. Il suit les règles entre champs ci-dessous. Sinon : `Inconsistent`.

### Les nombres

- Un champ entier du schéma (`"type": "integer"`) s'écrit en chiffres seuls : sans partie
  décimale, sans exposant, et jamais `-0`. `4.0`, `4e0` et `-0` sont refusés, même si leur
  valeur est entière.
- Un autre nombre s'écrit comme on veut (`2950`, `2950.0`, `-6.99519e1`) : seule sa valeur
  compte.
- Le lecteur arrondit chaque nombre au double le plus proche, comme `JSON.parse`. Deux écritures
  d'une même valeur donnent le même double : `-69.95129205644054` et `-69.951292056440540`. En
  Rust, cela demande la fonction `float_roundtrip` de serde_json.

### Les formats

Les motifs du schéma suivent ECMA-262 (JSON Schema). Le lecteur les applique tous, et aussi
`format` :
- `generated_at` est une date RFC 3339 avec un `T`, et un `Z` ou un décalage en heures et
  minutes. Le jour existe (pas de 29 février hors des années bissextiles, pas de 31 avril), et
  les secondes vont de 00 à 59 : pas de seconde intercalaire.
- `website` est une adresse `http` ou `https`, en minuscules, puis un nom de domaine : deux
  étiquettes au moins, la dernière en lettres ou en punycode (`xn--`). Ni utilisateur, ni port,
  ni adresse IP.
- `country`, `timezone` et `emergency_number` sont vérifiés pour leur syntaxe seule : un pays
  ou un fuseau inconnus de l'appareil n'empêchent pas de lire le paquet.
- Un texte affiché tel quel (nom, numéro de piste, attribution, horaires) n'a ni espace au début
  ou à la fin, ni caractère de contrôle. Un espace est ce que `\s` reconnaît en ECMA-262, U+FEFF
  et l'espace insécable compris : le `\s` d'autres langages (Rust) n'est pas le même.

### Les règles entre champs

Le schéma ne sait pas les dire. Le cœur les vérifie, et le pipeline relit chaque paquet par le
cœur avant de le publier.
- Les identifiants sont uniques dans chaque liste : `nodes`, `runs`, `lifts`, `pois`.
- Chaque `from` et `to` d'un segment ou d'une remontée, et le `node` d'un lieu quand il n'est pas
  `null`, nomment un nœud du paquet.
- La ligne d'un segment ou d'une remontée commence exactement à la position `[lon, lat, ele]` de
  son `from` et finit exactement à celle de son `to` : mêmes nombres, `null` compris, sans
  tolérance. Un double d'écart suffit à refuser le paquet.
- Une remontée relie deux nœuds différents.
- `bbox` : ouest ≤ est, sud ≤ nord, et il contient chaque nœud, chaque position de ligne et
  chaque lieu, bords compris et sans tolérance.
- `tiles` : `min_zoom` ≤ `max_zoom`.

### Les autres règles

- Chaque propriété est toujours présente, `null` quand la source ne la donne pas.
- Rien n'est propre à la France ([décision 0005](../docs/decisions/0005-le-monde-apres-la-v1.md)) :
  pays en ISO 3166-1, coordonnées WGS 84, unités SI, difficulté lue selon la convention du pays,
  numéro d'urgence et fuseau horaire dans le paquet.
- Un identifiant tient en 128 caractères : des minuscules et des chiffres, séparés par un seul
  `.`, `_` ou `-`.

## L'API du cœur

- Sa version monte à chaque changement qu'une app voit : fonction, type, champ, variante. Les
  trois apps se construisent depuis le même commit que le cœur : la version sert à tracer le
  changement et sa note, pas à négocier entre versions.
- Les erreurs gardent un champ `reason` pour les journaux, en anglais. Aucun champ d'erreur ne
  s'appelle `message` ni `cause` : les exceptions Kotlin en ont déjà
  ([uniffi-rs #2938](https://github.com/mozilla/uniffi-rs/issues/2938)).
- `BundleError` a une variante par erreur du [lecteur de référence](#lordre-de-lecture), et
  chacune son texte `bundle.error.<variante>` dans `strings/fr.json`.
- `ResortSummary` reprend chaque champ de `resort` du paquet, plus `attribution` et les
  nombres de pistes (tous types), de remontées et de lieux.
- La connexité suit sa spec : [`docs/specs/connexite.md`](../docs/specs/connexite.md).

## Les textes

- Une clé en minuscules à points (`map.offline.missing`), une seule fois dans le fichier.
- Le tutoiement, des phrases courtes ; jamais de « vous » ni d'impératif en « -ez ».
- Les variables entre accolades, en minuscules : `{resort}`.
- Rien qui ne vaille que pour un appareil quand le texte sert aussi sur le web : « cet
  appareil », pas « ton téléphone ».

## Les vérifications

Elles tournent dans `npm run test:repo`, l'étape `repo-tests` de `cargo xtask verify` et de la
CI.
- Le corpus du format ([`fixtures/minimal/`](../fixtures/minimal/README.md)) : le lecteur de
  référence des tests (`scripts/tests/lib/bundle.mjs`) lit chaque cas de `corpus.jsonl` comme
  il l'annonce (`scripts/tests/bundle-format.test.mjs`). Le cœur lit le même fichier et doit
  trouver les mêmes résultats.
- La mutation du schéma (`scripts/tests/bundle-schema-mutation.test.mjs`) : chaque contrainte
  du schéma est retirée à son tour, et un cas du corpus doit alors changer de verdict. Un mutant
  équivalent se justifie dans ce test et dans [`docs/verification.md`](../docs/verification.md).
- L'API du cœur et les textes (`scripts/tests/core-api.test.mjs`) : les erreurs contre le
  lecteur de référence et contre leurs textes, le résumé contre le schéma, et les règles des
  textes ci-dessus.
