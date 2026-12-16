# Couloir core

Ces consignes complètent le [`CLAUDE.md`](../CLAUDE.md) de la racine. Le couloir core possède
`core/`, et rien d'autre.

## Ce que c'est

`schuss-core` est la logique que partagent les apps iPhone, Android et web, et le pipeline :
- la lecture d'un paquet de station et la connexité (vague 1) ;
- puis les traces (J2) et les itinéraires (J3).

Les apps l'appellent par l'API de [`contracts/schuss.udl`](../contracts/schuss.udl), que le
couloir ffi expose à Swift, Kotlin et au web.

## Les règles du couloir

- **Le cœur est pur.** Il ne lit ni fichier, ni réseau, ni horloge, ni environnement, et ne
  lance ni processus ni thread. L'appelant lui donne des octets et des heures. Le compilateur
  le garantit ([décision 0007](../docs/decisions/0007-coeur-no-std.md)) :
  - le crate est `no_std`, avec `alloc` (`Vec`, `String`, `BTreeMap`…). Seuls ses tests ont
    `std` ;
  - l'étape `no-std` de `verify` et de la CI le construit pour `wasm32v1-none`, une cible sans
    `std` : une dépendance qui tire `std` y échoue aussi ;
  - pas de script de build ni de proc-macro à lui : ils tournent sur la machine qui compile,
    hors de ces règles. `build = false` reste dans [`Cargo.toml`](Cargo.toml) ;
  - pour un besoin nouveau, arrête-toi et demande-le.
- Les calculs en `f64` (`sqrt`, `sin`, `atan2`…) passent par le crate `libm`, qui donne les
  mêmes bits sur toutes les plateformes : un résultat doré est le même partout. Ajoute-le au
  premier besoin, avec `default-features = false` si une fonction par défaut dépend de la
  plateforme.
- Une table est une `BTreeMap` ou un `BTreeSet` d'`alloc::collections`, dont l'ordre ne dépend
  que des clés ; jamais une table de hachage.
- Une erreur porte une `reason` en anglais, pour les journaux. L'app montre le texte de
  [`strings/fr.json`](../strings/fr.json).
- Les noms suivent l'UDL : `open_bundle` dans l'UDL est `open_bundle` ici.
- Une dépendance a une version figée, passe `cargo deny` et se construit sans `std`, souvent
  avec `default-features = false`. Elle va dans [`Cargo.toml`](Cargo.toml) du couloir, jamais
  dans `[workspace.dependencies]`. Elle change `Cargo.lock`, seul fichier partagé du couloir :
  son conflit au rebase se règle comme le dit la
  [décision 0006](../docs/decisions/0006-ouverture-des-couloirs.md).
- Il te manque un outil, une étape de CI ou une exception d'audit : arrête-toi et demande-le.
  L'orchestrateur l'ajoute sur `main`, puis tu rebases.

## Ce qu'il lit sans y toucher

| Fichier | Ce que le cœur en fait |
|---|---|
| [`contracts/schuss.udl`](../contracts/schuss.udl) | l'API à fournir |
| [`contracts/README.md`](../contracts/README.md) | l'ordre de lecture d'un paquet, ses règles et ses erreurs |
| [`contracts/bundle.schema.json`](../contracts/bundle.schema.json) | le schéma du format 1 |
| [`fixtures/minimal/`](../fixtures/minimal/) | le corpus : pour chaque cas, le cœur donne le même résultat que le lecteur de référence (`scripts/tests/lib/bundle.mjs`) |
| [`docs/specs/connexite.md`](../docs/specs/connexite.md) | la règle et les critères de la connexité |
| [`fixtures/pralouvet-1850/`](../fixtures/pralouvet-1850/README.md) | la station de référence, avec son résumé et sa connexité attendus |

Un changement de l'un d'eux se demande dans le rapport de fin.

## Commandes

Dans Coder, depuis le worktree de la tâche, avec ta propre copie :
- pendant le travail : `projet run --copy <id> 'cargo nextest run -p schuss-core'`, et
  `projet run --copy <id> 'cargo build -p schuss-core --target wasm32v1-none --locked'` ;
- avant la PR : `projet run --copy <id> 'cargo xtask verify'`, puis
  `projet run --copy <id> 'git add -N . && cargo xtask verify --mutants'`.

## Tests

- Les tests d'intégration vont dans `core/tests/`, un fichier par sujet. Ce sont des crates à
  part, avec `std` : ils lisent les fixtures avec `include_str!`, `include_bytes!` ou `std::fs`.
- La lecture d'un paquet lit des données non fiables. Elle a donc en plus :
  - des propriétés (proptest), dans `core/tests/properties.rs`, avec les valeurs frontières
    épinglées ;
  - une cible de fuzz, dans `core/fuzz/`, son propre workspace cargo (comme le fait
    cargo-fuzz), avec son `Cargo.lock`. Ses graines, dans `core/fuzz/corpus/`, sont
    committées. Un test de `core/tests/` les rejoue sur la toolchain stable : il lit le dossier
    avec `read_dir`, et échoue quand il est vide. Elles tournent donc dans `verify` et la CI
    sans rien y changer.
  - Avec la première cible, l'orchestrateur ajoute `cargo deny` et `cargo audit` pour
    `core/fuzz/Cargo.lock`, et la nightly qui lance `cargo fuzz run`.
- La mutation du diff tourne dans `verify --mutants` et dans le job `rust mutants` de la CI.
  Chaque mutant manqué est tué par un test, ou justifié à côté du code : un commentaire donne la
  catégorie (équivalent, hors contrat…) et le risque résiduel, juste au-dessus d'un
  `#[mutants::skip]` (crate `mutants`, à ajouter au premier besoin). Jamais dans
  `docs/verification.md` ni dans `.cargo/mutants.toml`, qui sont à l'orchestrateur.
