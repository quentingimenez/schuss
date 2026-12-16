# 0007 : la pureté du cœur, mot à mot et dépendance par dépendance

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

Le cœur est pur : il ne lit ni fichier, ni réseau, ni horloge, ni environnement, et ne lance ni
processus ni thread, ni quand il tourne, ni quand il compile
([`core/CLAUDE.md`](../../core/CLAUDE.md)). Trois revues de la PR d'ouverture du couloir, dans
Coder, ont montré ce qui ne le garantit pas :
- des listes de `std` dans un `clippy.toml` : clippy acceptait dix-huit sorties absentes des
  listes, et ne regarde que le build de dev de la machine hôte ;
- construire le cœur sans `std` pour une cible, puis pour une matrice de cibles et de profils :
  un `extern crate std;` ou un `option_env!` sous un `cfg` que la matrice ne pose pas
  (`target_feature = "crt-static"`, `panic`, `simd128`, un profil ajouté, une ABI hors de la
  liste) y échappe toujours ;
- la liste des fichiers lus que cargo écrit (dep-info) : un chemin en `..` ou un lien
  symbolique la trompent, et elle ne garde pas les variables d'environnement lues ;
- refuser `option_env!` ou `#[path = …]` sous cette forme seulement : `use core::option_env as
  e;` renomme la macro, et un `macro_rules!` construit l'appel ou l'attribut à partir d'un
  identifiant reçu (`m!(path)`). Les deux compilent, essayés dans Coder.

## Choix

**Le code du cœur se lit mot à mot.** `xtask/tests/core_purity.rs` passe chaque fichier de
`core/src` à `xtask/src/purity.rs`, qui le découpe en mots (tokens) avec `proc-macro2` et
descend dans chaque groupe : corps de macros, attributs, code sous n'importe quel `cfg`. Ce
découpage suit celui de rustc pour l'édition 2024, que le test exige du cœur. Il refuse :
- partout, même comme nom de variable, les identifiants `std`, `env`, `option_env`, `include`,
  `include_str`, `include_bytes`, `path`, `unsafe`, `global_asm`, `no_mangle`, `export_name`,
  `link_section`, `debugger_visualizer` et `arch`, aussi en forme brute (`r#std`) ;
- tout `extern`, sauf l'item exact `extern crate alloc;` ;
- une expression de métavariable `${…}` ;
- tout attribut, même dans un `cfg_attr`, hors des ordinaires (`doc`, `cfg`, `cfg_attr`,
  `derive`, `inline`, `allow`, `test`…, liste `ATTRIBUTES`) et des outils `clippy`, `rustfmt` et
  `mutants`, et un attribut dont une macro donne le nom (`#[$…]`) ;
- un fichier qui commence par `#!` sans `[` : une ligne shebang, que rustc ignore et que
  `proc-macro2` lirait. Et un fichier qui commence par `---` : un frontmatter, que rustc 1.100.1
  refuse, et que le scan refuse déjà pour le jour où il sera stabilisé ;
- un lien symbolique, ou un fichier autre que `.rs`, dans `core/src`.

Il exige `#![cfg_attr(not(test), no_std)]` en tête de `lib.rs`, et que la bibliothèque du cœur
soit `core/src/lib.rs`. Sous `cfg(test)`, `std` reste lié (`println!` marche) : seul son nom est
refusé, et ce qui lit un fichier va dans `core/tests/`.

**Aucune option ne donne de `cfg` au cœur.** Ni un `.cargo/config.toml`, où qu'il soit dans le
dépôt, ni un workflow ne posent `rustflags`, `rustdocflags`, `--cfg` ou `linker`
(`core_purity`) : `cargo xtask no-std`, qui remplace ces options, ne les verrait pas. À son
ouverture, le couloir ffi construit le cœur sans `cfg` ni option de plus.

**Les dépendances s'approuvent une à une.** Dans `core_purity.rs` :
- chaque crate que la construction du cœur compile, directement ou non, pour toutes les
  plateformes, vient de crates.io (ni chemin, ni git) et figure, à sa version, dans `APPROVED`.
  La liste est vide ;
- aucune n'a de script de build ni de proc-macro, sauf celles de `COMPILE_TIME_CODE`, avec leur
  raison. La liste est vide, et `core/Cargo.toml` garde `build = false` ;
- le cœur n'a pas de fonctionnalité, et le workspace n'en allume aucune de ses dépendances que
  le cœur seul n'allume pas (`cargo tree`, pour chaque cible).

**`cargo xtask no-std` construit le cœur et ses dépendances sans `std`.** C'est une étape de
`verify`, que `rust.yml` lance avec la même ligne. Pour chaque cible de `TARGETS`, en dev et en
release, il construit le cœur seul contre une sysroot qui ne contient que `core`, `alloc` et
`compiler_builtins`, avec `-Funsafe_code`. Un test lance le vrai compilateur contre cette
sysroot, pour la machine hôte : `extern crate std;` y échoue, la même crate sans cette ligne y
compile.
- Les cibles sont celles des apps : `x86_64-unknown-linux-gnu` (le pipeline, les tests),
  `wasm32-unknown-unknown` (le web), `aarch64-apple-ios`, `aarch64-apple-ios-sim`,
  `aarch64-linux-android` et `x86_64-linux-android` (l'émulateur). Le couloir ffi ne construit
  le cœur pour aucune autre ; une cible nouvelle s'ajoute d'abord à `TARGETS`.
- Elles s'installent par un pas `rustup target add` du job `lint` de `rust.yml`, juste avant
  l'étape, et par le Dockerfile de Coder. `ci_pins` vérifie les deux listes et l'ordre.

**Le reste.**
- `rust.yml` n'a pas de filtre de chemins : il tourne sur chaque PR. `ci_pins` le vérifie.
- `core_version()` rend un littéral, que `core/tests/version.rs` compare à la version du
  workspace.
- Les graines du fuzz, committées, vont dans `core/fuzz/seeds/` ; `core/fuzz/corpus/` est
  ignoré.
- `core/clippy.toml` disparaît : les mots du source couvrent tout ce qu'il refusait.

## Raison

- **Les mots ne dépendent pas du `cfg`.** Un `cfg` choisit le code à compiler, et aucune
  matrice ne pose tous les `cfg`. Le scan lit tout le source, compilé ou non. Il ne développe
  pas les macros et ne résout pas les noms : il refuse des noms partout, et n'admet que des
  attributs connus. Il ne voit pas le code des dépendances, d'où leur revue, ni les options du
  compilateur, d'où le test des options.
- **L'identifiant, pas la forme.** Un `macro_rules!` ne fabrique un identifiant que par
  `${concat(…)}`, instable en Rust 1.100 et refusé quand même, et le cœur n'a pas de
  proc-macro : le nom interdit apparaît donc dans le source, quel que soit le détour.
- **Un test ne peut pas juger une dépendance.** Il ne voit ni ce qu'elle fait sous un `cfg` que
  nos cibles ne posent pas, ni un bloc `extern` pour une autre plateforme, ni un `env!` ou un
  `include!` dans son code, ni `std` derrière un `cfg`. Seule la lecture de son source, à une
  version donnée, en juge : d'où la liste `APPROVED`, que seul l'orchestrateur modifie. La
  construction sans `std` prouve en plus qu'elle compile sans `std` sur chaque cible des apps.
- **Les mêmes calculs partout.** Sans `std`, les fonctions de `f64` comme `sin` passent par le
  crate `libm`, écrit en Rust, qui donne les mêmes bits sur iPhone, Android, le web et Linux.
- **Un ordre déterministe.** `alloc` n'a pas de `HashMap` ; `BTreeMap` parcourt ses clés dans
  l'ordre.
- **Tous les couloirs lisent le cœur.** Un filtre de chemins sauterait ses contrôles quand un
  fichier lu change. Les cibles s'installent dans le seul job qui en a besoin, pas dans
  `rust-toolchain.toml` : sinon chaque job de chaque workflow les téléchargerait.

## Conséquences

- Les noms interdits le sont aussi pour une variable ou un champ : un chemin dans le domaine
  s'appelle `route`, pas `path`.
- Le couloir core ne peut pas ajouter de dépendance seul : il la demande, et l'orchestrateur
  l'ajoute à `APPROVED` après avoir lu son source, `libm` compris.
- Le crate `mutants` est une proc-macro : le cœur l'a en dépendance de dev seulement, et écrit
  `#[cfg_attr(test, mutants::skip)]`.
- `verify` garde treize étapes, quinze avec `--mutants`. L'étape `no-std` fait douze
  constructions, de moins d'une seconde chacune pour le cœur d'aujourd'hui. Le job `lint` de
  `rust.yml` télécharge cinq cibles de plus, environ quinze secondes dans Coder.
- `rust.yml` tourne aussi sur une PR qui ne change que la doc ou une app.
- `core/fuzz/` est un workspace cargo à part, avec son `Cargo.lock`. Son étape (`cargo deny` et
  `cargo audit` sur ce fichier) et la nightly qui lance `cargo fuzz run` arrivent avant la vague 1
  ([décision 0008](0008-fuzz-avant-la-vague-1.md)).
