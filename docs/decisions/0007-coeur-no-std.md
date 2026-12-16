# 0007 : le compilateur garantit la pureté du cœur

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

Le cœur est pur : il ne lit ni fichier, ni réseau, ni horloge, ni environnement, et ne lance ni
processus ni thread, ni quand il tourne, ni quand il compile
([`core/CLAUDE.md`](../../core/CLAUDE.md)). La PR d'ouverture du couloir le faisait respecter
par des listes : `core/clippy.toml` refusait des fonctions et des types de `std`, et un test
lisait le texte de `lib.rs`. La revue, dans Coder, a montré que clippy acceptait dix-huit
sorties absentes des listes (`UNIX_EPOCH.elapsed()`, `to_socket_addrs`, `env::vars_os`,
`thread::scope`, `HashMap::new`…) : une liste de `std` n'est jamais complète.

Une première version de cette décision rendait le cœur `no_std` et le construisait pour
`wasm32v1-none`, en debug, avec les fonctionnalités par défaut. La deuxième revue a montré ce
qui lui échappait :
- un `extern crate std;` sous `#[cfg(not(target_os = "none"))]`, `#[cfg(feature = "std")]` ou
  `#[cfg(not(debug_assertions))]` : cette seule construction ne le compilait jamais ;
- une fonctionnalité d'une dépendance qu'un autre membre du workspace allume : cargo l'unifie
  dans toute construction qui les réunit ;
- ce qui se lit à la compilation : `env!`, `option_env!`, `include!`, `include_str!`,
  `include_bytes!`, et le code d'un script de build ou d'une proc-macro d'une dépendance ;
- le filtre de chemins de `rust.yml`, qui sautait ces contrôles quand un fichier lu changeait.

## Choix

**Le cœur est `no_std`, avec `alloc`**, et `cargo xtask no-std` le prouve dans chaque
construction qu'on livre.
- `core/src/lib.rs` porte `#![cfg_attr(not(test), no_std)]`, `extern crate alloc;` et
  `#![forbid(unsafe_code, clippy::disallowed_macros)]`. Ses tests unitaires ont `std` ; ses
  tests d'intégration (`core/tests/`) sont des crates à part, avec `std`, qui lisent les
  fixtures et les graines du fuzz avec `std::fs`.
- `cargo xtask no-std` (`xtask/src/no_std.rs`), l'étape `no-std` de `verify`, que `rust.yml`
  lance avec la même ligne, construit le cœur seul, pour chaque cible de `TARGETS` et dans les
  profils `dev` et `release`. Il le construit contre une sysroot sans `std` :
  `target/no-std/sysroot`, où il copie de la toolchain `libcore`, `liballoc` et
  `libcompiler_builtins`, rien d'autre. `--sysroot` passe par `CARGO_ENCODED_RUSTFLAGS`, avec
  un `--target` explicite : cargo l'applique au cœur et à ses dépendances. Un `extern crate
  std;`, sous n'importe quel `cfg` vrai pour l'une de ces cibles et l'un de ces profils, y
  échoue.
- Les cibles de `TARGETS` sont celles où le cœur tourne : `x86_64-unknown-linux-gnu` (le
  pipeline, les tests), `wasm32-unknown-unknown` (le web), `aarch64-apple-ios`,
  `aarch64-apple-ios-sim`, `aarch64-linux-android` et `x86_64-linux-android` (l'émulateur). Le
  couloir ffi ne construit le cœur pour aucune autre. Il demande d'abord une cible nouvelle à
  l'orchestrateur, qui l'ajoute à `TARGETS`, au Dockerfile et à `rust.yml`.
- Après chaque construction, le fichier dep-info que cargo laisse liste chaque fichier que le
  compilateur a lu pour le cœur et pour ses dépendances par chemin, pas pour celles de
  crates.io : un fichier autre que les `.rs` de `core/src/` fait échouer la cible. Cela couvre
  `include!`, que clippy ne voit pas, `include_str!`, `include_bytes!` et `#[path]`. Les
  dépendances du cœur viennent donc de crates.io, jamais d'un chemin.
- `core/clippy.toml` refuse `env!`, `option_env!`, `include_str!` et `include_bytes!`
  (`disallowed-macros`), et `lib.rs` interdit de lever ce lint.
  `xtask/tests/core_purity.rs` lance clippy avec ce fichier sur une crate sonde, et vérifie
  chaque refus. Clippy ne lit que le `clippy.toml` le plus proche : celui du cœur reprend chaque
  réglage de celui de la racine, ce que vérifie `ci_pins`.
- Le cœur n'a pas de fonctionnalité, et `core_purity` le vérifie avec `cargo metadata`. Pour
  chaque cible, il vérifie aussi avec `cargo tree` que le workspace entier, avec
  `--all-features`, n'allume aucune fonctionnalité d'une dépendance normale du cœur que le cœur
  seul n'allume pas.
- Rien ne tourne à la compilation : `core/Cargo.toml` a `build = false`. Pour chaque cible,
  `core_purity` lit `cargo metadata --filter-platform` : ni le cœur, ni une dépendance normale
  n'a de script de build ou de proc-macro, sauf celles de `COMPILE_TIME_CODE`, chacune avec sa
  raison. Cette liste est vide.
- `core_version()` rend un littéral ; `core/tests/version.rs` le compare à la version du
  workspace.
- Les cibles s'installent par un pas `rustup target add` du job `lint` de `rust.yml`, juste
  avant `cargo xtask no-std`, et par le Dockerfile de Coder. `ci_pins` vérifie que les deux
  installent `TARGETS`, et que le pas précède l'étape.
- `rust.yml` n'a pas de filtre de chemins : il tourne sur chaque PR. `ci_pins` vérifie qu'il n'a
  ni `paths` ni `paths-ignore`.
- Les graines du fuzz, committées, vont dans `core/fuzz/seeds/`. `.gitignore` écarte
  `core/fuzz/corpus/`, que `cargo fuzz` remplit.

## Raison

- **Le compilateur ne peut pas oublier.** Sans `std`, il n'y a ni fichier, ni réseau, ni
  horloge, ni environnement, ni processus, ni thread, ni impression : rien à lister, et les
  dépendances suivent la même règle.
- **Chaque construction livrée, pas une seule.** Un `cfg` choisit le code selon la cible, le
  profil ou les fonctionnalités : seule une construction pour chaque cible et chaque profil
  voit tout le code qu'on livre. La sysroot réduite marche pour toutes les cibles, y compris
  celles dont `std` est installé pour les tests et les apps. `wasm32v1-none` disparaît : aucune
  app ne la livre.
- **Rien d'invisible.** Un script de build ou une proc-macro tourne sur la machine qui compile,
  avec `std` ; `env!` et `include_bytes!` lisent l'environnement et les fichiers de cette
  machine. Seul le dep-info du compilateur voit chaque fichier lu.
- **Les mêmes calculs partout.** Sans `std`, les fonctions de `f64` comme `sin` ou `atan2`
  n'existent pas. Le crate `libm`, écrit en Rust, donne les mêmes bits sur iPhone, Android, le
  web et Linux, alors que la bibliothèque mathématique de chaque système peut différer au
  dernier bit. Les résultats dorés deviennent les mêmes sur toutes les plateformes.
- **Un ordre déterministe.** `alloc` n'a pas de `HashMap`, dont l'ordre dépend d'une graine
  au hasard. `BTreeMap` parcourt ses clés dans l'ordre.
- **Sans `unsafe`.** Sans `std`, un bloc `unsafe extern "C"` atteindrait encore la
  bibliothèque C du système. Le lint du workspace l'interdit déjà ; `lib.rs` l'interdit aussi,
  pour que le cœur le garde sans `[lints]`.
- **Tous les couloirs lisent le cœur.** Un filtre de chemins doit nommer chaque fichier qu'un
  test ou le compilateur lit, et un oubli saute les contrôles sans le dire. Les pas `rustup
  target add` vivent dans le seul job qui en a besoin, pas dans `rust-toolchain.toml` : sinon
  chaque job de chaque workflow téléchargerait les cinq cibles de plus.

## Conséquences

- Les calculs en `f64` passent par `libm`, ajouté au premier besoin.
- Les tables du cœur sont des `BTreeMap` et des `BTreeSet`.
- Chaque dépendance du cœur se construit sans `std`, souvent avec
  `default-features = false`, sans script de build ni proc-macro : sinon `no-std` ou
  `core_purity` échoue.
- Le crate `mutants` est une proc-macro : le cœur l'a en dépendance de dev seulement, et écrit
  `#[cfg_attr(test, mutants::skip)]`.
- `verify` garde treize étapes, quinze avec `--mutants`. L'étape `no-std` fait douze
  constructions, de moins d'une seconde chacune pour le cœur d'aujourd'hui. Le job `lint` de
  `rust.yml` télécharge en plus cinq cibles, environ quinze secondes dans Coder.
- `rust.yml` tourne aussi sur une PR qui ne change que la doc ou une app.
- `core/fuzz/` est un workspace cargo à part, avec son `Cargo.lock`. Avec la première cible,
  l'orchestrateur ajoute `cargo deny` et `cargo audit` pour ce fichier, et la nightly qui lance
  `cargo fuzz run`.
