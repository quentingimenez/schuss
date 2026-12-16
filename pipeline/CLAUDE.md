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

La lecture et l'écriture arrivent avec la vague 1. Aujourd'hui, la bibliothèque donne la version
du format qu'elle écrit, `FORMAT_VERSION`, et le binaire l'affiche avec
`schuss-pipeline --version`.

## Les règles du couloir

- **Jamais de réseau.** Le pipeline lit les fichiers locaux que lui donne sa ligne de commande.
  Télécharger OpenSkiMap et l'extrait de Geofabrik est le travail du workflow qui le lancera
  (J1), jamais du crate ni de ses tests.
- **Pur au cœur.** La lecture et la transformation sont des fonctions pures, sur des octets ou
  des valeurs, dans la bibliothèque. Seul le binaire (`src/main.rs`) lit et écrit des fichiers.
  Les propriétés et le fuzz visent les fonctions pures.
- **Une sortie déterministe.** La même entrée donne les mêmes octets : des `BTreeMap`, des
  identifiants triés, et `generated_at` reçu en argument, jamais lu dans l'horloge.
- **En flux.** L'extrait de la France pèse plusieurs gigaoctets : il se lit en flux, jamais en
  entier en mémoire.
- **Rien de propre à la France**
  ([décision 0005](../docs/decisions/0005-le-monde-apres-la-v1.md)) : le pays est un
  paramètre, et la convention de difficulté, le fuseau et le numéro d'urgence sont des champs.
- **Chaque paquet est relu par le cœur** (`schuss_core`) avant d'être écrit, dès que le cœur a
  `open_bundle` ([contrats](../contracts/README.md#les-règles-entre-champs)). Un paquet que le
  cœur refuse n'est pas écrit.
- **ODbL** : chaque paquet porte la licence `ODbL-1.0` et l'attribution de
  [`docs/donnees.md`](../docs/donnees.md#lattribution).
- Une erreur porte une `reason` en anglais, pour les journaux.
- Une dépendance va dans le [`Cargo.toml`](Cargo.toml) du couloir, jamais dans
  `[workspace.dependencies]`. Elle change `Cargo.lock` : son conflit au rebase se règle comme
  le dit la [décision 0006](../docs/decisions/0006-ouverture-des-couloirs.md).
- Il te manque une étape de CI, un outil, une exception de licence (`deny.toml`) ou d'alerte, ou
  un changement de contrat : arrête-toi et demande-le. L'orchestrateur l'ajoute sur `main`, puis
  tu rebases.

## Ce qu'il lit sans y toucher

| Fichier | Ce que le pipeline en fait |
|---|---|
| [`contracts/bundle.schema.json`](../contracts/bundle.schema.json) | le format qu'il écrit ; `FORMAT_VERSION` suit son `format_version` |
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
  - une cible de fuzz, dans `pipeline/fuzz/`, son propre workspace cargo (comme le fait
    cargo-fuzz), avec son `Cargo.lock`. Ses graines, dans `pipeline/fuzz/seeds/`, sont
    committées ; `pipeline/fuzz/corpus/`, que `cargo fuzz` remplit, est ignoré. Un test de
    `pipeline/tests/` rejoue les graines sur la toolchain stable : il lit `pipeline/fuzz/seeds/`
    avec `read_dir`, et échoue quand le dossier est vide ;
  - avec la première cible, l'orchestrateur ajoute `cargo deny` et `cargo audit` pour
    `pipeline/fuzz/Cargo.lock`, et la nightly qui lance `cargo fuzz run`.
- La mutation du diff tourne dans `verify --mutants` et dans le job `rust mutants` de la CI.
  Chaque mutant manqué est tué par un test, ou justifié à côté du code : un commentaire donne
  la catégorie (équivalent, hors contrat…) et le risque résiduel, juste au-dessus d'un
  `#[cfg_attr(test, mutants::skip)]`. Le crate `mutants` va en `[dev-dependencies]`, au premier
  besoin. Jamais dans `docs/verification.md` ni dans `.cargo/mutants.toml`, qui sont à
  l'orchestrateur.
