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
  lance ni processus ni thread. L'appelant lui donne des octets et des heures.
  - [`clippy.toml`](clippy.toml) refuse les fonctions de `std` qui en sortent, et `lib.rs`
    interdit de les permettre (`forbid`). Pour un besoin nouveau, arrête-toi et demande-le.
  - Les tests, eux, lisent les fixtures avec `include_str!` ou `include_bytes!`.
- Une erreur porte une `reason` en anglais, pour les journaux. L'app montre le texte de
  [`strings/fr.json`](../strings/fr.json).
- Les noms suivent l'UDL : `open_bundle` dans l'UDL est `open_bundle` ici.
- Une dépendance a une version figée et passe `cargo deny`. Elle va dans
  [`Cargo.toml`](Cargo.toml) du couloir, jamais dans `[workspace.dependencies]`. Elle change
  `Cargo.lock`, seul fichier partagé du couloir : son conflit au rebase se règle comme le dit la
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
- pendant le travail : `projet run --copy <id> 'cargo nextest run -p schuss-core'` ;
- avant la PR : `projet run --copy <id> 'cargo xtask verify'`, puis
  `projet run --copy <id> 'git add -N . && cargo xtask verify --mutants'`.

## Tests

- Les tests d'intégration vont dans `core/tests/`, un fichier par sujet.
- La lecture d'un paquet lit des données non fiables. Elle a donc en plus :
  - des propriétés (proptest), dans `core/tests/properties.rs`, avec les valeurs frontières
    épinglées ;
  - une cible de fuzz, dans `core/fuzz/` (un workspace à part, comme le fait cargo-fuzz).
    Ses graines, dans `core/fuzz/corpus/`, sont rejouées par un test de `core/tests/` sur la
    toolchain stable : elles tournent donc dans `verify` et la CI sans rien y changer. La
    nightly lance `cargo fuzz run` ; l'orchestrateur l'ajoute avec la nightly du jalon 0.
- La mutation du diff tourne dans `verify --mutants` et dans le job `rust mutants` de la CI.
  Chaque mutant manqué est tué par un test, ou justifié à côté du code : un commentaire donne la
  catégorie (équivalent, hors contrat…) et le risque résiduel, juste au-dessus d'un
  `#[mutants::skip]` (crate `mutants`, à ajouter au premier besoin). Jamais dans
  `docs/verification.md` ni dans `.cargo/mutants.toml`, qui sont à l'orchestrateur.
