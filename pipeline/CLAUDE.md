# Couloir pipeline

Ces consignes complètent le [`CLAUDE.md`](../CLAUDE.md) de la racine. Le couloir pipeline
possède `pipeline/`, et rien d'autre.

## Ce que c'est

`schuss-pipeline` fabrique les paquets de station ([données](../docs/donnees.md)) :
- il lit le GeoJSON d'OpenSkiMap (pistes, remontées, domaines) et un extrait d'OpenStreetMap
  (lieux) ;
- il écrit un paquet par station, au format de
  [`contracts/bundle.schema.json`](../contracts/bundle.schema.json), puis un index des stations
  (J1).

Aujourd'hui, `bundle` lit les domaines, les pistes et les remontées d'OpenSkiMap, construit le
graphe d'un domaine et écrit son paquet. Le binaire le fait avec `schuss-pipeline bundle`
(une ligne de commande fausse affiche son usage), et `schuss-pipeline --version` affiche la version
du crate et celle du format (`FORMAT_VERSION`). Les lieux d'OpenStreetMap et l'index des stations
viennent plus tard (J1).

## Les règles du couloir

- **Jamais de réseau.** Le pipeline lit les fichiers locaux que lui donne sa ligne de commande.
  Télécharger OpenSkiMap et l'extrait de Geofabrik est le travail du workflow qui le lancera
  (J1), jamais du crate ni de ses tests.
- **En flux, et pur.** L'extrait de la France pèse plusieurs gigaoctets : il se lit en flux,
  jamais en entier en mémoire.
  - La bibliothèque lit dans un `impl BufRead` (ou un itérateur de blocs) et écrit dans un
    `impl Write`. Elle n'ouvre jamais de fichier, et ne lit ni l'horloge ni l'environnement.
  - Seul le binaire (`src/main.rs`) ouvre des fichiers.
  - Les tests, les propriétés et le fuzz lui donnent des tranches d'octets.
  - Une propriété vérifie qu'un lecteur qui rend des morceaux de toute taille, jusqu'à un octet,
    donne le même résultat qu'un seul bloc.
- **Une sortie déterministe.** La même entrée donne les mêmes octets : des `BTreeMap`, des
  identifiants triés, et `generated_at` reçu en argument, jamais lu dans l'horloge.
- **Rien de propre à la France**
  ([décision 0005](../docs/decisions/0005-le-monde-apres-la-v1.md)) : le pays est un
  paramètre, et la convention de difficulté, le fuseau et le numéro d'urgence sont des champs.
- **Chaque paquet est relu par le cœur** (`schuss_core::open_bundle`) avant d'être écrit
  ([contrats](../contracts/README.md#les-règles-entre-champs)). Un paquet que le cœur refuse
  n'est pas écrit.
- **ODbL** : chaque paquet porte la licence `ODbL-1.0` et l'attribution de
  [`docs/donnees.md`](../docs/donnees.md#lattribution).
- Une erreur porte une `reason` en anglais, pour les journaux.
- Une dépendance va dans le [`Cargo.toml`](Cargo.toml) du couloir, jamais dans
  `[workspace.dependencies]`. Elle change `Cargo.lock` : son conflit au rebase se règle comme
  le dit la [décision 0006](../docs/decisions/0006-ouverture-des-couloirs.md).
- Un crate dont le cœur dépend aussi se prend avec les seules fonctionnalités que le cœur lui
  donne, sans `std` s'il le prend sans `std`. Cargo unifie les fonctionnalités du workspace, et
  `the_workspace_turns_on_no_feature_of_the_core_dependencies` (`xtask/tests/core_purity.rs`)
  échoue dès que le pipeline en allume une de plus. S'il t'en faut plus, arrête-toi et
  demande-le à l'orchestrateur.
- Il te manque une étape de CI, un outil, une exception de licence (`deny.toml`) ou d'alerte, ou
  un changement de contrat : arrête-toi et demande-le. L'orchestrateur l'ajoute sur `main`, puis
  tu rebases.

## Ce qu'il lit sans y toucher

| Fichier | Ce que le pipeline en fait |
|---|---|
| [`contracts/bundle.schema.json`](../contracts/bundle.schema.json) | le format qu'il écrit ; `FORMAT_VERSION` suit son `format_version` |
| [`contracts/README.md`](../contracts/README.md) | les nombres, les formats et les règles entre champs que chaque paquet suit |
| [`fixtures/`](../fixtures/) | la station de référence ([`pralouvet-1850`](../fixtures/pralouvet-1850/README.md)) et le corpus du format ([`minimal`](../fixtures/minimal/)) |
| [`core/`](../core/CLAUDE.md) | `schuss_core`, qui relit chaque paquet |

Un changement de l'un d'eux se demande dans le rapport de fin.

## Commandes

Dans Coder, depuis le worktree de la tâche, avec ta propre copie :
- pendant le travail : `projet run --copy <id> 'cargo nextest run -p schuss-pipeline'` ;
- avant la PR : `projet run --copy <id> 'cargo xtask verify'`, puis
  `projet run --copy <id> 'git add -N . && cargo xtask verify --mutants'`.

## Tests

- Les tests d'intégration vont dans `pipeline/tests/`, un fichier par sujet. Cargo les lance
  depuis `pipeline/` : ils lisent `../contracts/…` et `../fixtures/…`. Le binaire se teste par
  `env!("CARGO_BIN_EXE_schuss-pipeline")`, dans un dossier vide à lui.
- Les entrées sont des fichiers du dépôt, jamais téléchargés.
- Les sorties dorées vont dans `pipeline/tests/data/`, ou viennent de `fixtures/`, qui se lit
  sans y toucher.
- Le pipeline lit des données non fiables. Ses parseurs ont donc en plus :
  - des propriétés (proptest), dans `pipeline/tests/properties.rs`, avec les valeurs frontières
    épinglées ;
  - une cible de fuzz, dans `pipeline/fuzz/`, son propre workspace cargo. `cargo fuzz init`
    n'écrit ni `[workspace]`, ni `license`, ni lock : ajoute-les, et committe le `Cargo.lock`.
    Chaque cible est un `[[bin]]` dont le fichier est dans `fuzz_targets/`, comme l'écrit
    `cargo fuzz add`. Ses graines, non vides, dans `pipeline/fuzz/seeds/<cible>/`, sont
    committées ; `pipeline/fuzz/corpus/`, que `cargo fuzz` remplit, est ignoré. Un test de
    `pipeline/tests/` rejoue les graines sur la toolchain stable : il lit chaque dossier de
    `pipeline/fuzz/seeds/` avec `read_dir`, et échoue quand l'un d'eux est vide.
- Le reste existe déjà ([décision 0008](../docs/decisions/0008-fuzz-avant-la-vague-1.md)) :
  `cargo xtask fuzz-check`, dans `verify` et la CI, vérifie que cibles, `[[bin]]` et graines se
  correspondent, puis passe rustfmt, clippy, `cargo deny` et `cargo audit` sur
  `pipeline/fuzz/` ; une crate de fuzz ailleurs le fait échouer. La nightly lance chaque cible
  45 s. Une tâche n'ajoute donc que `pipeline/fuzz/` et le test qui rejoue ses graines. Pour
  fuzzer dans Coder :
  `projet run --copy <id> 'cargo xtask fuzz --seconds 60'`.
- La mutation du diff tourne dans `verify --mutants` et dans le job `rust mutants` de la CI.
  Chaque mutant manqué est tué par un test, ou justifié à côté du code : un commentaire donne
  la catégorie (équivalent, hors contrat…) et le risque résiduel, juste au-dessus d'un
  `#[cfg_attr(test, mutants::skip)]`. Le crate `mutants` va en `[dev-dependencies]`, au premier
  besoin. Jamais dans `docs/verification.md` ni dans `.cargo/mutants.toml`, qui sont à
  l'orchestrateur.
