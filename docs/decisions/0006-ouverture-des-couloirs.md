# 0006 : l'orchestrateur ouvre chaque couloir avant sa première tâche

- Date : 16 décembre 2026
- Statut : accepté. Pour web, android et ios, « L'ordre » est remplacé par la
  [décision 0012](0012-ouverture-parallele-des-apps.md) : ils s'ouvrent en parallèle. La taille
  d'une PR est celle de la [décision 0022](0022-taille-des-pr.md).

## Contexte

Un couloir n'écrit que dans ses dossiers ([`CLAUDE.md`](../../CLAUDE.md), « Couloirs »). Mais un
couloir qui démarre a besoin de fichiers qui ne sont pas à lui :
- ses workflows, dans `.github/workflows/` ;
- les étapes de `cargo xtask verify` qui les rejouent, dans `xtask/` ;
- ses outils dans l'image Coder, dans `.devcontainer/Dockerfile` ;
- des fichiers de la racine : `members` de `Cargo.toml`, les cibles de `rust-toolchain.toml`,
  une licence dans `deny.toml`, un runner dans `.cargo/config.toml`, `.gitattributes`,
  `.github/dependabot.yml` ;
- son `CLAUDE.md`, rangé dans son dossier mais écrit par l'orchestrateur.

Ces fichiers changent ensemble. Le test anti-divergence
([vérification](../verification.md)) refuse une commande de workflow qu'aucune étape ne
rejoue, et `ci_pins` ([décision 0004](0004-ci-sans-image-commune.md)) une version d'outil qui
diffère entre l'image et la CI. Si chaque tâche de la vague 1 les touchait, sept agents
écriraient en même temps dans `xtask/src/verify.rs`, le Dockerfile et la racine.

## Choix

**Une PR d'ouverture par couloir, avant la vague 1.** L'orchestrateur l'écrit, ou la confie à un
seul agent à la fois. Elle contient :
- le squelette du dossier (crate, projet Gradle, package Swift, app Vite) et la commande qui le
  construit et le teste ;
- un premier vrai test, qui échoue avant le squelette ;
- **toutes les étapes que le couloir aura au jalon 0**, même sur un code minimal : tests,
  mutation du diff, fichiers générés à jour, contraste (design), `.ipa` (ios), émulateur
  (android). Les graines du fuzz du cœur n'ont pas besoin d'étape : un test du couloir les
  rejoue sur la toolchain stable, et la nightly lance `cargo fuzz run` ;
- ses outils dans l'image Coder, aux mêmes versions que ses workflows ;
- les fichiers de la racine dont il a besoin ;
- son `CLAUDE.md` : ses commandes, ses outils de test et de mutation, ce qu'il lit.

**Les workflows.**
- Les crates Rust (core, pipeline, ffi, wasm) rejoignent le workspace : `rust.yml` les suit déjà
  et lance `--workspace`, comme `verify`. Un workflow à part ne sert qu'aux chaînes d'outils hors
  cargo : bindgen et wasm pour ffi, design, web, android et ios.
- Un couloir peut avoir deux workflows : un que `verify` rejoue, et un dans `NOT_REPLAYED`
  (`xtask/src/verify.rs`), avec sa raison. Y va ce que le test anti-divergence ne peut pas
  rejouer : iOS (macOS), l'émulateur Android (une action, une matrice, KVM), Bombadil (un simple
  avertissement, `continue-on-error`).
- Le test anti-divergence n'admet que des listes fermées (actions, entrées, variables) : la PR
  d'ouverture les étend, avec la raison de chaque ajout (`setup-java`, la validation du wrapper
  Gradle, `upload-artifact`…).
- Les commandes partent de la racine, puisque `working-directory` est refusé :
  `android/gradlew -p android …`, `npm --prefix web …`.

**L'ordre.** Les PR d'ouverture s'écrivent, se vérifient et se mergent l'une après l'autre :
core, pipeline, ffi, design, web, android, puis ios. Le pipeline et ffi dépendent du crate core ;
iOS passe en dernier, à cause de sa CI macOS lente ([agents](../agents.md), « Merger sans file
d'attente »).

**L'espace Coder.** Il n'a qu'une image par projet, et `projet run` refuse une copie dont le
devcontainer diffère de celui de l'espace. Avant le `verify` d'une PR d'ouverture qui change le
Dockerfile, l'orchestrateur reconstruit l'espace (`projet --no-open --rebuild schuss`), quand
rien n'y tourne. Les autres branches reprennent ensuite le Dockerfile de `main` par un rebase.

**Pendant une vague**, chaque tâche n'écrit que dans son couloir, avec une seule exception :
`Cargo.lock` (voir Conséquences). Une tâche qui a besoin d'un outil, d'une étape, d'une
exception de licence ou d'alerte (`deny.toml`, `.cargo/audit.toml`) s'arrête et le demande.
L'orchestrateur l'ajoute sur `main` quand rien ne tourne dans Coder, et la tâche rebase. Il en va
de même quand une dépendance entraîne la version d'un outil : `wasm-bindgen-cli` suit le crate
`wasm-bindgen`, les navigateurs de Playwright suivent `@playwright/test`. `ci_pins` vérifiera
ces couples dès qu'ils existeront.

**Les mutants justifiés vivent dans le couloir**, à côté du code : un commentaire dit la
catégorie et le risque résiduel, au-dessus de ce qui écarte le mutant dans l'outil
(`#[mutants::skip]` en Rust, `// Stryker disable next-line` en TypeScript, `// muter:disable`
en Swift, une exclusion de Pitest dans le Gradle du couloir). `docs/verification.md` et
`.cargo/mutants.toml` ne gardent que les mutants de l'orchestrateur (`xtask/`, `scripts/`).

**Le npm du web vit dans `web/`** : son `package.json`, son `package-lock.json` et son audit
dans `web.yml`. Le `package.json` de la racine ne sert qu'aux scripts du dépôt.

## Raison

- Les fichiers partagés n'ont qu'un auteur à la fois, et les tâches parallèles ne se gênent
  pas.
- Le test anti-divergence et `ci_pins` restent verts à chaque merge, puisque chaque PR
  d'ouverture change ensemble le workflow, l'étape et l'image.
- L'espace Coder ne se reconstruit qu'entre deux PR d'ouverture ou deux vagues : une
  reconstruction arrête tout ce qui y tourne, sessions d'agents comprises.
- L'ordre suit les dépendances : un couloir ne s'ouvre qu'une fois ouverts ceux qu'il lit.

## Conséquences

- La vague 1 démarre après ces sept PR. Ses tâches ne contiennent plus de travail de CI : la
  production de l'`.ipa` et la chaîne d'outils de ffi sont dans leur PR d'ouverture.
- `CLAUDE.md` donne à l'orchestrateur les fichiers de la racine et `scripts/`, et dit où vivent
  les mutants justifiés ; [agents](../agents.md) dit la même chose.
- Une PR ne compte pas ses fichiers générés dans ses 400 lignes : lockfiles, métadonnées de
  vérification de Gradle, wrapper Gradle, `project.pbxproj`.
- `Cargo.lock` est à la racine et généré : un couloir Rust qui ajoute une dépendance le change,
  et deux tâches peuvent le changer en même temps. Une tâche n'ajoute pas de
  `[workspace.dependencies]`, seulement des dépendances dans le `Cargo.toml` de son couloir. Au
  rebase, quand `Cargo.lock` est en conflit, dans Coder :
  1. `git checkout --ours Cargo.lock` (pendant un rebase, `--ours` est le côté de `main`) ;
  2. `cargo update --workspace`, qui n'ajoute que ce qui manque, sans monter le reste ;
  3. `git add Cargo.lock`, puis `git rebase --continue`, à refaire pour chaque commit en
     conflit ;
  4. `cargo xtask verify` sur le commit rebasé.

  L'orchestrateur le fait sur ses branches et celles des agents ; WardenPro le fait lui-même
  sur les siennes.
