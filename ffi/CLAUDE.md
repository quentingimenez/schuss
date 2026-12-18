# Couloir ffi

Ces consignes complètent le [`CLAUDE.md`](../CLAUDE.md) de la racine. Le couloir ffi possède
`ffi/` et `wasm/`, et rien d'autre. Le choix des outils et ses raisons sont dans la
[décision 0009](../docs/decisions/0009-couloir-ffi.md).

## Ce que c'est

Deux crates exposent l'API du cœur, [`contracts/schuss.udl`](../contracts/schuss.udl), aux apps :
- `schuss-ffi` (`ffi/`), pour Swift et Kotlin, par UniFFI. `build.rs` génère l'échafaudage
  depuis le contrat ; les types de l'UDL sont définis dans `ffi/src/api.rs`, à part du cœur, qui
  ne dépend jamais d'UniFFI. Le binaire `uniffi-bindgen` (fonctionnalité `cli`) écrit les
  liaisons Kotlin et Swift, committées dans `ffi/bindings/` ;
- `schuss-wasm` (`wasm/`), pour le web, par wasm-bindgen, écrit à la main avec les noms
  d'UniFFI : fonctions, méthodes et champs en lowerCamelCase, types et variantes comme dans
  l'UDL. Les enregistrements sont des classes aux champs `readonly` ; `BundleError` est une
  classe, levée par `openBundle`, dont `variant` dit l'erreur, et dont chaque champ (`reason`,
  `found`) vaut `undefined` hors de sa variante. Ses déclarations TypeScript sont committées
  dans `wasm/bindings/`.

Les liaisons appellent le cœur pour de vrai : `core_version`, `open_bundle` et ses erreurs,
puis le résumé et la connexité d'un `Resort`. Chaque type du cœur passe par une conversion
`From`, champ par champ, sans trier ni recalculer. Ses tests lisent Pralouvet 1850 et chaque cas
du corpus du format (`fixtures/minimal/corpus.jsonl`, ses cas en base64 compris) par UniFFI
(Rust) et par wasm (Rust sur l'hôte, et JavaScript sous Node par `wasm/tests/glue.mjs`).
L'appel depuis Kotlin et Swift est testé dans les couloirs android et ios.

## Les règles du couloir

- **La même API partout.** Le web suit l'UDL nom pour nom : `ffi/tests/parity.rs` compare les
  déclarations TypeScript au contrat (fonctions, types, champs, variantes, `undefined`), et
  échoue au moindre écart.
- **Les liaisons committées sont celles des outils, octet pour octet.** `cargo xtask bindings`
  les régénère dans `target/bindings/` et les compare. Quand l'API change, copie
  `target/bindings/ffi/*` dans `ffi/bindings/` et `target/bindings/wasm/schuss_wasm.d.ts` dans
  `wasm/bindings/` (depuis Coder, par `scp`), sans jamais les retoucher à la main. Jamais de
  `.so`, `.a` ni `.wasm` committé.
- **Les paniques.** UniFFI rattrape une panique à la frontière et la rend en erreur à Swift et
  Kotlin : garde `panic = "unwind"`, le défaut. Sur wasm32, une panique tue l'instance
  WebAssembly, que l'app web doit alors jeter. Le cœur ne panique sur aucune entrée : sa cible
  de fuzz sur `open_bundle` (couloir core, vague 1) le vérifie. Ce couloir n'ajoute aucun
  `unwrap` sur une donnée des apps.
- **Le code non sûr.** L'échafaudage d'UniFFI exporte ses fonctions C avec
  `#[unsafe(no_mangle)]` : `ffi/Cargo.toml` refuse le code non sûr (`deny`) au lieu de
  l'interdire, le module `scaffolding` de `ffi/src/lib.rs` l'admet, lui seul, et
  `ffi/src/api.rs` l'interdit (`forbid`). Ce module inclut l'échafaudage et ne contient rien
  d'autre : `ffi/tests/lints.rs` le vérifie. Le reste du code va dans `api.rs`.
- **Les cibles.** Le cœur ne se construit que pour les cibles de `xtask/src/no_std.rs` : wasm32,
  iOS et son simulateur, Android et son émulateur, Linux. Une autre se demande d'abord.
- **MPL-2.0.** UniFFI est sous MPL-2.0, admise dans `deny.toml` pour ses seules crates. Ses
  fichiers restent sous MPL-2.0, et les liaisons générées de `ffi/bindings/` se traitent comme
  telles. Chaque app nomme UniFFI dans son écran des licences, avec le lien vers ses sources.
- Une dépendance va dans le `Cargo.toml` de son crate, épinglée (`=x.y.z`) pour UniFFI et
  wasm-bindgen ; `wasm-bindgen` suit la version du CLI de l'image et de `ffi.yml`
  (`xtask/tests/ci_pins.rs`). Elle change `Cargo.lock` : son conflit au rebase se règle comme le
  dit la [décision 0006](../docs/decisions/0006-ouverture-des-couloirs.md).
- Il te manque une étape de CI, un outil, une exception de licence ou d'alerte, ou un
  changement de contrat : arrête-toi et demande-le. L'orchestrateur l'ajoute sur `main`, puis
  tu rebases.

## Ce qu'il lit sans y toucher

| Fichier | Ce que le couloir en fait |
|---|---|
| [`contracts/schuss.udl`](../contracts/schuss.udl) | l'API, source de l'échafaudage, des liaisons et du test de parité |
| [`fixtures/`](../fixtures/) | la station de référence, que les tests donnent à `open_bundle` |
| [`core/`](../core/CLAUDE.md) | `schuss_core`, que les deux crates exposent |

Un changement de l'un d'eux se demande dans le rapport de fin. L'app Android construit sa
`.so` (cargo-ndk) et teste les liaisons Kotlin ; l'app iOS teste les liaisons Swift, en CI
macOS : ces tests vont dans leurs couloirs.

## Commandes

Dans Coder, depuis le worktree de la tâche, avec ta propre copie :
- pendant le travail : `projet run --copy <id> 'cargo nextest run -p schuss-ffi -p schuss-wasm
  --all-features'`, puis `cargo test -p schuss-wasm --target wasm32-unknown-unknown --locked`
  (sous Node) et `cargo xtask bindings` ;
- avant la PR : `projet run --copy <id> 'cargo xtask verify'`, puis
  `projet run --copy <id> 'git add -N . && cargo xtask verify --mutants'`.

`verify` rejoue aussi `.github/workflows/ffi.yml` : `bindings`, `wasm-tests`, et les
bibliothèques statiques d'iOS (`ios`, `ios-sim`, `cargo rustc --crate-type staticlib`), que
Linux construit sans Xcode.

## Tests

- Les tests d'intégration vont dans `ffi/tests/` et `wasm/tests/`, un fichier par sujet. Cargo
  les lance depuis le dossier du crate : ils lisent `../contracts/…` et `../fixtures/…`.
- Chaque conversion et chaque variante d'erreur a son test, dans chaque crate.
- `wasm/tests/node.rs` tourne sous Node (`#![cfg(target_arch = "wasm32")]`) : il lit chaque
  valeur comme JavaScript la reçoit, par `js_sys::Reflect`. `wasm/tests/api.rs` teste le même
  code sur l'hôte, où la mutation le voit. `wasm/tests/glue.mjs` appelle la colle JavaScript
  que génère wasm-bindgen, comme l'app web : `cargo xtask bindings` le lance sous Node.
- La mutation du diff tourne dans `verify --mutants` (avec `--all-features`, pour
  `uniffi-bindgen`) et dans le job `rust mutants` de la CI. Chaque mutant manqué est tué par un
  test, ou justifié à côté du code : un commentaire donne la catégorie (équivalent, hors
  contrat…) et le risque résiduel, juste au-dessus d'un `#[cfg_attr(test, mutants::skip)]`. Le
  crate `mutants` va en `[dev-dependencies]`, au premier besoin. Jamais dans
  `docs/verification.md` ni dans `.cargo/mutants.toml`, qui sont à l'orchestrateur.
