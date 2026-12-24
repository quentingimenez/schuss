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

### La difficulté

`difficulty` garde la valeur d'OpenStreetMap (`piste:difficulty`). L'app la lit selon la
`difficulty_convention` de la station, et en tire un niveau, le même sur les trois plateformes :

| `difficulty` | `europe` | `north_america` | `japan` |
|---|---|---|---|
| `novice` | vert | vert | vert |
| `easy` | bleu | vert | vert |
| `intermediate` | rouge | bleu | rouge |
| `advanced` | noir | noir | noir |
| `expert` | double noir | double noir | double noir |
| `freeride` | freeride | freeride | freeride |
| `extreme` | extrême | extrême | extrême |
| `null` | aucun | aucun | aucun |

- Une difficulté connue ne ressemble jamais à une difficulté inconnue : `expert`, `freeride` et
  `extreme` gardent leur niveau partout.
- `null` n'a pas de niveau : la piste se dessine sans couleur de difficulté, et sans pictogramme.
- Sur la carte, la couleur dit le niveau. Les pictogrammes de niveau vont dans la légende, la
  fiche piste et les listes, et sur la carte seulement avec l'option d'accessibilité
  ([décision 0018](../docs/decisions/0018-pictogrammes-de-la-carte.md)).
- Ces règles ne changent pas les octets du paquet : elles ne montent pas `format_version`.

### Les autres règles

- Chaque propriété est toujours présente, `null` quand la source ne la donne pas.
- Rien n'est propre à la France ([décision 0005](../docs/decisions/0005-le-monde-apres-la-v1.md)) :
  pays en ISO 3166-1, coordonnées WGS 84, unités SI, difficulté lue selon la convention du pays,
  numéro d'urgence et fuseau horaire dans le paquet.
- Un identifiant tient en 128 caractères : des minuscules et des chiffres, séparés par un seul
  `.`, `_` ou `-`.
- `attribution` est le crédit des données du paquet. Une app qui a ouvert le paquet montre cette
  ligne sur la carte, telle quelle, et aucun autre crédit. Tant qu'aucun paquet n'est ouvert,
  elle montre le texte `map.attribution`. Le crédit du style de carte ne s'affiche jamais dans
  une app ([décision 0020](../docs/decisions/0020-credit-de-la-carte.md)). Cette règle ne change
  pas les octets du paquet : elle ne monte pas `format_version`.

## L'API du cœur

- Sa version monte à chaque changement qu'une app voit : fonction, type, champ, variante. Les
  trois apps se construisent depuis le même commit que le cœur : la version sert à tracer le
  changement et sa note, pas à négocier entre versions. L'empreinte de chaque version de l'UDL
  sans ses commentaires est une fixture dorée, `fixtures/golden/api-v<version>.sha256` : un
  changement sans nouvelle version fait échouer un test.
- L'API 1 couvre ce dont la vague 1 a besoin : ouvrir un paquet, son résumé et sa connexité. Ce
  que la carte dessine (la géométrie et la difficulté des pistes, les remontées, les lieux, les
  tuiles) arrive avec l'API 2, avant la vague 2, quand la vague 1 aura montré comment chaque app
  donne ses sources à MapLibre.
- `open_bundle` reçoit les octets du fichier, pour que l'étape 1 de l'ordre de lecture (l'UTF-8)
  se joue dans le cœur. Il lève `BundleError`.
- `BundleError` a une variante par erreur du [lecteur de référence](#lordre-de-lecture). Chacune
  a son texte `bundle.error.<variante>`, le nom de la variante passé en snake_case :
  `bundle.error.unsupported_version`.
- `Malformed` et `Inconsistent` gardent un champ `reason` pour les journaux, en anglais.
  `UnsupportedVersion` donne la version trouvée, `found`, en `u32` : l'étape 2 de l'ordre de
  lecture refuse une version plus grande que 4 294 967 295, et le corpus a un cas à cette
  limite.
- Aucun champ d'erreur ne porte, une fois écrit en lowerCamelCase comme UniFFI le fait en
  Kotlin, le nom d'un membre de `Throwable` : `message`, `cause`, `localizedMessage`,
  `stackTrace`, `suppressed` ([uniffi-rs #2938](https://github.com/mozilla/uniffi-rs/issues/2938)).
- `ResortSummary` reprend chaque champ de `resort` du paquet, plus `attribution` et les nombres
  de pistes (tous types), de remontées et de lieux. Chaque champ a le type qui porte sa valeur,
  avec `?` exactement quand le schéma admet `null`.
- `Connectivity` donne les champs de sa spec, dans son ordre :
  [`docs/specs/connexite.md`](../docs/specs/connexite.md).
- Les commentaires `///` de l'UDL deviennent la documentation des liaisons Swift et Kotlin.

## Les textes

- Une clé en minuscules à points (`map.offline.missing`), une seule fois dans le fichier.
- Le tutoiement, des phrases courtes. Jamais de « vous », de « votre », ni d'impératif de
  « vous » (« -ez », « faites », « dites ») ; le nom « rendez-vous » reste permis, sauf en tête
  de phrase, où il serait l'impératif de « se rendre ».
- L'impératif en « tu », boutons compris : « Démarre l’enregistrement », comme « Choisis ta
  station » dans [`docs/identite.md`](../docs/identite.md). Jamais d'infinitif en tête de
  phrase : après un point, un deux-points ou un tiret, ni derrière « ne pas » ou « se ».
- La typographie française : une espace insécable (U+00A0, ou l'espace fine U+202F) avant `:`,
  `;`, `!`, `?` et `»`, et après `«`, pour que la ponctuation ne passe jamais seule à la
  ligne ; l'apostrophe `’`, jamais `'` ni une autre (`‘`, `´`, `ʼ`).
- Du texte en NFC, sans caractère de contrôle ou invisible ni séparateur de ligne.
- Rien qui ne vaille que pour un appareil quand le texte sert aussi sur le web : « cet
  appareil », pas « ton téléphone ».
- `poi.kind.<type>` : le nom de chaque type de lieu du schéma, pour la légende de la carte.
- `map.attribution` : la ligne de crédit de la carte tant qu'aucun paquet n'est ouvert. Ensuite,
  c'est l'`attribution` du paquet
  ([décision 0020](../docs/decisions/0020-credit-de-la-carte.md)).

### Les variables

Entre accolades, en minuscules. Chacune a sa ligne ici, et l'app la remplit avec ce qu'elle
nomme : un champ du résumé, ou une fonction de l'API sans argument et qui ne peut pas échouer.
C'est un texte ou un nombre entier, jamais un champ qui peut être nul ou qui n'est pas du texte.

| Variable | Ce qu'elle contient |
|---|---|
| `{resort}` | Le nom de la station (`ResortSummary.name`) |
| `{number}` | Le numéro des secours, tel qu'on le compose (`ResortSummary.emergency_number`) |
| `{version}` | La version du cœur (`core_version()`) |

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
  lecteur de référence et contre leurs textes, la signature d'`open_bundle`, le résumé contre le
  schéma (types compris), la connexité contre sa spec, l'empreinte de l'API, et les règles des
  textes ci-dessus.
- La station de référence (`scripts/tests/pralouvet.test.mjs`) : le lecteur lit son paquet, son
  résumé et sa connexité attendus suivent l'API et la spec, et elle garde un cas de chaque
  critère qu'une station peut montrer
  ([`fixtures/pralouvet-1850/`](../fixtures/pralouvet-1850/README.md)).
- Les fixtures dorées (`scripts/tests/golden.test.mjs`, règles dans `scripts/ci/golden.mjs`) :
  une PR peut ajouter un fichier ordinaire dans
  [`fixtures/golden/`](../fixtures/golden/README.md), jamais en modifier, supprimer, renommer,
  changer le mode d'un, ni laisser un attribut git en réécrire les octets à la sortie. Le README
  du dossier peut changer, pas disparaître.
