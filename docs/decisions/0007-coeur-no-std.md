# 0007 : le compilateur garantit la pureté du cœur

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

Le cœur est pur : il ne lit ni fichier, ni réseau, ni horloge, ni environnement, et ne lance ni
processus ni thread ([`core/CLAUDE.md`](../../core/CLAUDE.md)). La PR d'ouverture du couloir le
faisait respecter par des listes : `core/clippy.toml` refusait des fonctions et des types de
`std`, `lib.rs` interdisait de lever ces lints, et un test vérifiait ce texte.

La revue de cette PR, dans Coder, a montré que cela ne tenait pas :
- avec `-D warnings`, clippy a accepté dix-huit sorties absentes des listes :
  `UNIX_EPOCH.elapsed()`, `to_socket_addrs`, `Path::exists`, `env::vars_os`, `option_env!`,
  `thread::scope`, `process::abort`, `dbg!`, `UnixStream::connect`, `HashMap::new`… Une liste
  de `std` n'est jamais complète ;
- le test lisait le texte de `lib.rs` : l'attribut en commentaire le passait encore ;
- un `core/build.rs` tournait sans aucune de ces règles ;
- `rust.yml` ne se lançait pas quand `core/clippy.toml` ou un autre fichier non Rust du cœur
  changeait.

## Choix

**Le cœur est `no_std`, avec `alloc`**, et une cible sans `std` le prouve.
- `core/src/lib.rs` porte `#![cfg_attr(not(test), no_std)]` et `extern crate alloc;`. Ses
  tests unitaires ont `std` ; ses tests d'intégration (`core/tests/`) sont des crates à part,
  avec `std` : ils lisent les fixtures et le corpus du fuzz.
- Une étape `no-std` de `cargo xtask verify` et de `rust.yml` lance
  `cargo build -p schuss-core --target wasm32v1-none --locked`. Cette cible n'a pas de `std` :
  ni le cœur, ni ses dépendances ne peuvent l'atteindre, même par `extern crate std;`.
- `rust-toolchain.toml` installe la cible (`targets`) et le Dockerfile de Coder l'ajoute aussi.
  `ci_pins` vérifie que les deux installent les mêmes cibles, et chaque cible qu'une étape
  construit.
- `core/Cargo.toml` a `build = false`, et le couloir n'a ni script de build ni proc-macro.
- `core/clippy.toml`, le `forbid` de `lib.rs` et le test qui lisait son texte disparaissent.
  Clippy lit de nouveau le `clippy.toml` de la racine pour le cœur.
- `rust.yml` se lance quand un fichier de `core/` change. `ci_pins` le vérifie pour chaque
  fichier de chaque membre du workspace, et pour chaque fichier qu'un membre embarque avec
  `include_str!` ou `include_bytes!`.

## Raison

- **Le compilateur ne peut pas oublier.** Sans `std`, il n'y a ni fichier, ni réseau, ni
  horloge, ni environnement, ni processus, ni thread, ni impression : rien à lister, et les
  dépendances suivent la même règle.
- **Les mêmes calculs partout.** Sans `std`, les fonctions de `f64` comme `sin` ou `atan2`
  n'existent pas. Le crate `libm`, écrit en Rust, donne les mêmes bits sur iPhone, Android, le
  web et Linux, alors que la bibliothèque mathématique de chaque système peut différer au
  dernier bit. Les résultats dorés deviennent les mêmes sur toutes les plateformes.
- **Un ordre déterministe.** `alloc` n'a pas de `HashMap`, dont l'ordre dépend d'une graine
  au hasard. `BTreeMap` parcourt ses clés dans l'ordre.
- La cible `wasm32v1-none` est déjà dans la toolchain stable, et le cœur ira de toute façon
  vers le web en wasm.

## Conséquences

- Les calculs en `f64` passent par `libm`, ajouté au premier besoin.
- Les tables du cœur sont des `BTreeMap` et des `BTreeSet`.
- Chaque dépendance du cœur se construit sans `std`, souvent avec
  `default-features = false` : sinon l'étape `no-std` échoue.
- `verify` a une étape de plus, `no-std`, après `doc` : treize étapes, quinze avec
  `--mutants`.
- Le compilateur ne refuse pas ce qui se lit à la compilation (`env!`, `include_bytes!`) :
  cela reste au jugement de la revue.
- `core/fuzz/` est un workspace cargo à part, avec son `Cargo.lock`. Avec la première cible,
  l'orchestrateur ajoute `cargo deny` et `cargo audit` pour ce fichier, et la nightly qui lance
  `cargo fuzz run`. `.gitignore` écarte déjà ses sorties (`target/`, `artifacts/`,
  `coverage/`), pas son corpus.
