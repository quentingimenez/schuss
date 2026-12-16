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
  lance ni processus ni thread, ni quand il tourne, ni quand il compile. L'appelant lui donne
  des octets et des heures ([décision 0007](../docs/decisions/0007-coeur-no-std.md)) :
  - son code est lu mot à mot, quel que soit le `cfg`, macros et attributs compris, par
    `xtask/tests/core_purity.rs`. Partout dans `core/src`, même comme nom de variable, il
    refuse `std`, `env`, `option_env`, `include`, `include_str`, `include_bytes`, `path`,
    `unsafe`, `global_asm`, `no_mangle`, `export_name`, `link_section`, `debugger_visualizer` et
    `arch`, tout `extern` sauf `extern crate alloc;`, `${…}`, les attributs autres que les
    ordinaires (liste `ATTRIBUTES` de `xtask/src/purity.rs`), un fichier qui commence par `#!`
    ou `---`, les liens symboliques et les fichiers autres que `.rs`. Il exige
    `#![cfg_attr(not(test), no_std)]` en tête de `lib.rs` ;
  - le crate est donc `no_std`, avec `alloc` (`Vec`, `String`, `BTreeMap`…). Sous `cfg(test)`,
    `std` est lié (`println!` marche), seul son nom est refusé : ce qui lit un fichier va dans
    `core/tests/` ;
  - il n'a pas de fonctionnalité (`[features]`), et `build = false` reste dans
    [`Cargo.toml`](Cargo.toml) ;
  - pour un besoin nouveau, arrête-toi et demande-le.
- **Une dépendance se demande.** L'orchestrateur lit son source, puis l'ajoute, à une version,
  à `APPROVED` dans `xtask/tests/core_purity.rs` : sans cela, le test échoue. Elle vient de
  crates.io, n'a ni script de build ni proc-macro, et `cargo xtask no-std` la construit sans
  `std` pour chaque cible des apps, en dev et en release. Une fois approuvée, elle va dans
  [`Cargo.toml`](Cargo.toml) du couloir, souvent avec `default-features = false`, jamais dans
  `[workspace.dependencies]`. Elle change `Cargo.lock`, seul fichier partagé du couloir : son
  conflit au rebase se règle comme le dit la
  [décision 0006](../docs/decisions/0006-ouverture-des-couloirs.md).
- Les calculs en `f64` (`sqrt`, `sin`, `atan2`…) passent par le crate `libm`, qui donne les
  mêmes bits sur toutes les plateformes : un résultat doré est le même partout. Demande-le au
  premier besoin.
- Une table est une `BTreeMap` ou un `BTreeSet` d'`alloc::collections`, dont l'ordre ne dépend
  que des clés ; jamais une table de hachage.
- Une erreur porte une `reason` en anglais, pour les journaux. L'app montre le texte de
  [`strings/fr.json`](../strings/fr.json).
- Les noms suivent l'UDL : `open_bundle` dans l'UDL est `open_bundle` ici.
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
  `projet run --copy <id> 'cargo xtask no-std'` ;
- avant la PR : `projet run --copy <id> 'cargo xtask verify'`, puis
  `projet run --copy <id> 'git add -N . && cargo xtask verify --mutants'`.

## Tests

- Les tests d'intégration vont dans `core/tests/`, un fichier par sujet. Ce sont des crates à
  part, avec `std` : ils lisent les fixtures avec `std::fs`, depuis `core/`, où cargo les lance
  (`../fixtures/…`).
- La lecture d'un paquet lit des données non fiables. Elle a donc en plus :
  - des propriétés (proptest), dans `core/tests/properties.rs`, avec les valeurs frontières
    épinglées ;
  - une cible de fuzz, dans `core/fuzz/`, son propre workspace cargo. `cargo fuzz init`
    n'écrit ni `[workspace]`, ni `license`, ni lock : ajoute-les, et committe le `Cargo.lock`.
    Chaque cible est un `[[bin]]` dont le fichier est dans `fuzz_targets/`, comme l'écrit
    `cargo fuzz add`. Ses graines, non vides, dans `core/fuzz/seeds/<cible>/`, sont committées ;
    `core/fuzz/corpus/`, que `cargo fuzz` remplit, est ignoré. Un test de `core/tests/` rejoue
    les graines sur la toolchain stable : il lit chaque dossier de `core/fuzz/seeds/` avec
    `read_dir`, et échoue quand l'un d'eux est vide.
  - Le reste existe déjà ([décision 0008](../docs/decisions/0008-fuzz-avant-la-vague-1.md)) :
    `cargo xtask fuzz-check`, dans `verify` et la CI, vérifie que cibles, `[[bin]]` et graines
    se correspondent, puis passe rustfmt, clippy, `cargo deny` et `cargo audit` sur
    `core/fuzz/` ; une crate de fuzz ailleurs le fait échouer. La nightly lance chaque cible
    45 s. Une tâche n'ajoute donc que `core/fuzz/` et le test qui rejoue ses graines. Pour
    fuzzer dans Coder :
    `projet run --copy <id> 'cargo xtask fuzz --seconds 60'`.
- La mutation du diff tourne dans `verify --mutants` et dans le job `rust mutants` de la CI.
  Chaque mutant manqué est tué par un test, ou justifié à côté du code : un commentaire donne
  la catégorie (équivalent, hors contrat…) et le risque résiduel, juste au-dessus d'un
  `#[cfg_attr(test, mutants::skip)]`. Le crate `mutants` est une proc-macro : ajoute-le au
  premier besoin, en `[dev-dependencies]` seulement. Jamais dans `docs/verification.md` ni dans
  `.cargo/mutants.toml`, qui sont à l'orchestrateur.
