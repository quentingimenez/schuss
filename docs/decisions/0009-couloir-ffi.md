# 0009 : l'ouverture du couloir ffi

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

Le couloir ffi expose l'API 1 du cœur ([`contracts/schuss.udl`](../../contracts/schuss.udl)) à
Swift, Kotlin et au web ([architecture](../architecture.md)). Sa PR d'ouverture
([décision 0006](0006-ouverture-des-couloirs.md)) pose les deux crates, leurs liaisons
committées, leurs tests et leurs étapes de CI, avant la vague 1. Le cœur se construit sans `cfg`
ni option de plus ([décision 0007](0007-coeur-no-std.md)).

## Choix

**UniFFI 0.33.0 pour Swift et Kotlin** (`ffi/`, crate `schuss-ffi`) :
- l'échafaudage vient de l'UDL du contrat, par `build.rs`. L'UDL vit hors du crate :
  `generate_scaffolding_for_crate` reçoit le nom du crate, que `generate_scaffolding` chercherait
  dans un `Cargo.toml` au-dessus de l'UDL, celui du workspace, qui n'a pas de paquet ;
- les types de l'UDL sont définis dans le crate, à part du cœur, qui ne dépend jamais d'UniFFI ;
  chacun se convertira depuis le cœur par `From` à la vague 1 ;
- les liaisons Kotlin et Swift (avec l'en-tête et le modulemap) viennent de la bibliothèque
  (mode bibliothèque d'UniFFI), sans formatage, par le binaire `uniffi-bindgen` du crate
  (fonctionnalité `cli`). Celui d'UniFFI cherche l'UDL dans `src/` : le nôtre lui donne le
  contrat, et ne lit ni `uniffi.toml` ni `cargo metadata`. Le paquet Kotlin est celui par
  défaut, `uniffi.schuss` ;
- l'échafaudage exporte ses fonctions C avec `#[unsafe(no_mangle)]`. `ffi/Cargo.toml` reprend
  les lints du workspace, mais refuse le code non sûr (`deny`) au lieu de l'interdire : le
  module `scaffolding` de `ffi/src/lib.rs`, qui inclut l'échafaudage et rien d'autre, l'admet,
  lui seul, et `ffi/src/api.rs`, qui porte le code, l'interdit (`forbid`). `ffi/tests/lints.rs`
  vérifie les deux.

**wasm-bindgen 0.2.130 pour le web** (`wasm/`, crate `schuss-wasm`), écrit à la main avec les
noms d'UniFFI. Les enregistrements sont des classes aux champs `readonly` ; les énumérations, des
unions de chaînes ; `BundleError`, une classe levée par `openBundle` (`@throws` dans son doc),
avec `variant` et un champ `T | undefined` par champ de ses variantes. Une classe plutôt qu'une
union typée (tsify) : elle se lit sans dépendance de plus, et le `.d.ts` la type. Les
déclarations viennent de `wasm-bindgen --target web`, sans wasm-pack.

**Les liaisons sont committées et vérifiées.** `cargo xtask bindings` construit chaque
bibliothèque, régénère ses liaisons dans `target/bindings/`, et les compare octet pour octet à
`ffi/bindings/` et `wasm/bindings/schuss_wasm.d.ts`. Un test de cargo ne connaît pas le chemin
d'un `cdylib`, d'où une tâche. Générées deux fois de suite, elles sont identiques. Le test de
parité (`ffi/tests/parity.rs`) lit l'UDL avec `uniffi_udl` et le `.d.ts` avec un petit lecteur,
puis compare fonctions, types, champs, variantes et `undefined`.

**Les tests** : ceux de Rust tournent dans `rust.yml`, comme chaque crate ; ceux du crate wasm
sous Node, par wasm-bindgen-test 0.3.80 et le runner de `.cargo/config.toml`. Les bibliothèques
statiques d'iOS se construisent sous Linux, sans Xcode, pour `aarch64-apple-ios` et
`aarch64-apple-ios-sim` (`cargo rustc --crate-type staticlib`).

**La CI** : `ffi.yml` a deux jobs, liaisons et wasm d'un côté, iOS de l'autre, sur chaque PR.
`verify` en rejoue chaque ligne (étapes `bindings`, `wasm-tests`, `ios`, `ios-sim`). Pour lui,
les listes fermées du test anti-divergence s'étendent de deux choses : `CARGO_WASM_BINDGEN`, la
version du CLI, et les lignes `rustup target add` dont chaque cible est une cible des apps
(`xtask/src/no_std.rs`). Ces listes sont communes à tous les workflows rejoués : chacun d'eux
admet désormais les deux, pas `ffi.yml` seul. Le CLI wasm-bindgen a la version du crate
`wasm-bindgen` de `Cargo.lock`, dans l'image Coder comme dans la CI (`ci_pins`) : un autre refuse
le `.wasm`. La mutation du diff passe `--all-features`, pour construire et muter
`uniffi-bindgen`.

**Les paniques.** UniFFI rattrape une panique à la frontière par `catch_unwind` et la rend en
erreur : on garde `panic = "unwind"` pour les apps natives. Sur wasm32, une panique tue
l'instance, que l'app web doit jeter. Le cœur ne panique sur aucune entrée : sa cible de fuzz
sur `open_bundle`, à la vague 1, le vérifie. Rien n'est construit ici pour ça.

**Avant la vague 1** : `core_version` est vrai ; `open_bundle` refuse tout paquet en `Malformed`
(« the core cannot read bundles yet ») ; un `Resort` ne peut pas exister, son champ est d'un
type sans valeur.

## Les licences

UniFFI est sous MPL-2.0. `deny.toml` l'admet par une exception pour chacune de ses crates, jamais
pour les autres ; seules `uniffi` et `uniffi_core` partent dans les apps, les autres tournent à
la compilation. Ce que la MPL-2.0 demande :
- ses fichiers restent sous MPL-2.0, et leurs sources disponibles : chaque app nomme UniFFI dans
  son écran des licences, avec le lien vers ses sources ;
- les liaisons générées (`ffi/bindings/`) se traitent comme des fichiers sous MPL-2.0 ;
- le reste de l'app garde sa licence ([décision 0002](0002-licence-du-code.md)).

`basic-toml`, sans mainteneur (RUSTSEC-2026-0374), vient d'`askama_derive`, qui compile les
gabarits d'`uniffi_bindgen` : il ne lit que sa configuration, à la compilation, et ne part dans
aucune app. L'alerte est écartée dans `deny.toml` et `.cargo/audit.toml`, à retirer dès
qu'askama s'en passe.

## Les versions

| Outil | Version |
|---|---|
| `uniffi`, `uniffi_bindgen`, `uniffi_udl`, `uniffi_meta` | 0.33.0 |
| `wasm-bindgen` et `wasm-bindgen-cli` | 0.2.130 |
| `wasm-bindgen-test` | 0.3.80 |
| `js-sys` | 0.3.107 |
| `camino` | 1.2.6 |

## Ce qui n'est pas fait ici

- la `.so` d'Android (cargo-ndk) et le test JVM des liaisons Kotlin : couloir android ;
- les tests Swift des liaisons : couloir iOS, en CI macOS ;
- les conversions depuis le cœur et le vrai `Resort` : tâche ffi de la vague 1 ;
- la cible de fuzz sur `open_bundle` : couloir core, vague 1.
