# Vérification : le pipeline de LiveChat, appliqué à Schuss

> **État : en place pour Rust, les scripts du dépôt, le design, le web, iOS et Android.**
> `cargo xtask verify` et la CI existent pour les crates Rust (le cœur, qui lit un paquet et
> mesure sa connexité, le pipeline, qui fait un paquet d'un domaine d'OpenSkiMap, et les
> liaisons du cœur, `ffi` et `wasm`),
> les scripts du dépôt, les workflows, le couloir design (jetons et
> contraste, et le style de carte de `style/`), le couloir web (une coquille : format, lint,
> types, Vitest, build, Playwright avec axe), SchussKit (iOS, sous Linux) et le couloir android
> (une coquille : ktlint, Android Lint, tests JVM, Paparazzi, build debug, OSV-Scanner ;
> l'émulateur en CI seulement) ; `--mutants` mute le diff Rust, les scripts de `scripts/ci/`, le
> JavaScript de `style/` et les lignes changées de `design/`, de `web/` et d'`android/`, et la
> CI mute le diff Rust de chaque PR. L'app iOS se construit et se teste en CI macOS seulement ;
> Muter y mute les fichiers source de SchussKit que la PR change
> ([décision 0014](decisions/0014-couloir-ios.md)).
> Le fuzz a son étape `fuzz-check` et sa nightly, qui lance aussi la mutation complète de
> `design/` ([la nuit](#la-nuit)) ; il a deux cibles, `open_bundle` (`core/fuzz/`) et `geojson`
> (`pipeline/fuzz/`). Tant qu'une étape n'existe pas, rien de ce qu'elle couvrirait ne peut être
> présenté comme vérifié.

Schuss reprend les règles et les outils de LiveChat (`docs/rust/verification.md`, `AGENTS.md`,
le skill `verify` du dépôt LiveChat). Il les étend aux couloirs que LiveChat n'a pas : iOS, wasm
et la carte. Au jalon 0, ce document a un compagnon : `.claude/skills/verify/SKILL.md`, le skill
que suivent tous les agents.

## Le principe d'architecture

La logique vit dans le cœur Rust, où les tests sont rapides, tournent dans Coder et se prêtent
bien à la mutation. Chaque app garde à part sa logique propre, dans un module sans interface,
comme le `android/core` de LiveChat :
- `android/core` en Kotlin pur ;
- `ios/SchussKit`, un package Swift sans UIKit ni SwiftUI, que `swift test` lance aussi sous
  Linux dans Coder ;
- `web/src/lib`.

Les vues ne contiennent aucune logique.

## Le flux obligatoire de tout changement écrit par un agent

1. **La spec d'abord** : le comportement attendu est écrit avant le code.
2. **Les tests rouges d'abord** : le test qui prouve la règle existe et échoue avant
   l'implémentation. Un agent testeur les écrit sur la branche de la tâche, puis l'agent
   d'implémentation reprend la même branche.
3. **L'implémentation**, puis `cargo xtask verify`, qui doit sortir en 0.
4. **La mutation, en tuer ou justifier** : `cargo xtask verify --mutants`.
   - L'étape échoue tant qu'il reste un mutant manqué.
   - Chaque mutant manqué est tué par un test, ou justifié (catégorie, risque résiduel) :
     à côté du code dans un couloir, dans la section [Mutants justifiés](#mutants-justifiés)
     pour l'orchestrateur.
   - Règle : zéro manqué non justifié.
5. **Le sabotage** : casser l'invariant du produit, jamais le harnais de test.
   - Le test nommé doit échouer avec un message exploitable.
   - On revient ensuite au fichier exact, octet pour octet (hash vérifié).
   - La preuve va dans le corps du commit.
   - Un test qui ne tourne que sur un émulateur ou sur le simulateur se sabote dans la CI
     ([les preuves sur appareil](#les-preuves-sur-appareil-par-sabotage-dans-la-ci)).
6. **La revue adversariale** par un second agent indépendant, avant le merge. Il cherche :
   - les tests invincibles ou recopiés de l'implémentation ;
   - les sabotages qui cassent le harnais au lieu du produit ;
   - le réseau, le DNS ou les sous-processus hors contrat ;
   - les fichiers hors périmètre ;
   - les générateurs qui évitent les entrées intéressantes.

   Chaque constat donne un `fichier:ligne` et un test correctif. Chaque jalon a aussi deux
   revues d'ensemble : A à mi-parcours, B à la fin.
7. **Un canary avant tout déploiement** (au jalon 5), jamais sans le go explicite de
   l'utilisateur.

Toutes les commandes de compilation et de test tournent dans Coder, jamais sur le PC :
`projet run --copy <id> "<commande>"`.

## Ce que chaque test doit prouver

Ce sont les règles de l'`AGENTS.md` de LiveChat.
- Un correctif s'accompagne d'un test qui reproduit le bug tel qu'il se produisait. Une
  fonctionnalité s'accompagne de trois tests au moins : le cas nominal, un cas limite, et le cas
  où la nouveauté ne doit rien changer.
- Le test fait partie du même diff et de la même PR, jamais « plus tard ».
- **Interdits** :
  - affaiblir, ignorer ou supprimer un test pour faire passer le code (un test désactivé exige
    sa justification `fichier:ligne` dans la PR) ;
  - des assertions recopiées de l'implémentation ;
  - un test qui ne peut pas échouer ;
  - tester le harnais à la place du produit ;
  - ajouter un test que la CI ne lance pas, sans le dire.
- **Un kill probabiliste n'est pas un kill** : dans les tests de propriétés, on épingle les
  valeurs frontières exactes, une par bras de mutant.
- La section `## Tests` de la PR liste les tests ajoutés (fichier et nom) et les commandes
  lancées avec leur résultat. Elle n'est jamais vide ; sinon elle dit « Non applicable : … ».
- **Une limite connue se corrige, elle ne s'accepte pas** : dans la même tâche, ou par un agent
  dédié lancé tout de suite. Une nightly rouge « par conception » ou un score non mesuré sont
  des défauts.
- Une suite se lance une seule fois, avec la sortie redirigée dans un log, et on lit le vrai
  code de sortie. Un run vert ne se relance pas « pour vérifier ».

## Les preuves sur appareil, par sabotage dans la CI

Coder n'a ni émulateur Android ni simulateur iOS. Un test qui ne tourne que là se sabote donc
dans la CI, sur une branche qui ne sera jamais mergée :

1. **Une branche de diagnostic** part de la branche de la tâche : `diag/android-<sujet>`. Sa PR
   est un brouillon, et son corps dit qu'elle ne se merge pas.
2. **Elle casse l'invariant du produit, jamais un test.** Sur Android, l'app lit dans une
   variable (`Sabotage.which`) ce qu'elle doit mal faire. Une classe de test
   (`SabotageDiagnostic`) lance les tests visés plusieurs fois sous chaque sabotage, et
   plusieurs fois sans sabotage. Ni l'une ni l'autre n'existe sur `main`.
3. **Ses tests échouent exprès**, avec le rapport pour message : `android-emulator.yml` ne garde
   le rapport des tests que d'un run en échec. `android emulator` et `ci-gate` sont donc rouges
   sur cette PR.
4. **Le résultat va dans le corps du commit** qui porte le test, ou le changement que le test
   tient, sur la branche de la tâche : la branche de diagnostic, le numéro du run, l'appareil et
   le schéma, puis pour chaque sabotage le test nommé, « rouge N sur N » et son message, et
   « 0 rouge sur M » sans sabotage. Ce qui n'a pas été lu se dit aussi : l'autre émulateur, le
   schéma sombre.
5. **La PR est fermée sans merge, et la branche reste** : avec le run, elle est la preuve. Une
   branche qu'un commit cite ne se repousse plus : une autre mesure prend une autre branche.

Un sabotage qui ne fait rougir aucun test se rapporte tel quel : il dit ce que les tests sur
appareil ne tiennent pas.

Faits ainsi, sur les émulateurs de l'API 26 et de l'API 37.0 :
- `diag/android-map-cover-sabotage` (#142, run 51761676821), dans le corps de `aea4fbd` pour
  l'API 37.0 et dans celui de la PR #89 pour l'API 26 ;
- `diag/android-map-ask-sabotage` (#133, run 51739699278, sur le commit `c50d480`, que la
  branche, repoussée depuis, ne porte plus), dans le corps de `86b2361` ;
- `diag/android-map-sabotage` (#123, run 51739338447), dans le corps de `1303846`.

Une mesure sans sabotage suit la même voie : `diag/android-first-frames` (#99) a mesuré l'image
que la carte perd sur l'émulateur de l'API 26.

Sur iOS, des branches `sabotage/ios-<sujet>` cassent l'app de la même façon, sur le simulateur
de la CI, et leurs PR en brouillon sont fermées sans merge. Leurs résultats sont dans les
PR de la carte (#82, #85, #107 ; #108 pour le schéma de l'appareil) et dans le commentaire de
fermeture de chacune, pas dans le corps d'un commit.

Ces preuves viennent des émulateurs et du simulateur de la CI. Rien n'y a tourné sur un
téléphone.

## `cargo xtask verify`

Comme dans LiveChat :
- Il rejoue la batterie de la CI étape par étape, avec une ligne `PASS <étape>` ou
  `FAIL <étape>` par étape. Son code de sortie est le nombre d'étapes en échec.
- Les arguments de chaque étape sont copiés mot pour mot des workflows. Un test
  (`xtask/src/verify.rs`, module `tests`) lit les workflows et échoue si les deux divergent,
  dans un sens comme dans l'autre.
- `--locked` partout. La vérification qui compte tourne en ligne, comme la CI. `--offline`
  ajoute le drapeau hors-ligne de chaque outil (`--offline`, `--no-fetch` pour `cargo audit`,
  `--cargo-arg=--offline` pour cargo-mutants) : c'est un repli quand le réseau manque. Il lit
  les caches remplis par un passage en ligne, et la base d'alertes locale peut être plus vieille
  que celle de la CI : un vert hors-ligne ne remplace pas un vert en ligne. npm n'a pas d'audit
  hors-ligne : `npm-audit` interroge toujours le registre public de npm (`--offline=false
  --registry=https://registry.npmjs.org/`), et échoue sans réseau.
- L'alias `cargo xtask` compile xtask avant de lancer la tâche. Cette compilation ne voit pas le
  `--offline` de la tâche, et peut aller sur le réseau. Hors réseau, donne-le aussi à cargo :
  `cargo --offline xtask verify --offline`, ou `CARGO_NET_OFFLINE=true cargo xtask …`.
- `--mutants` ajoute, après la batterie, l'étape `mutants` : cargo-mutants sur les lignes `.rs`
  changées depuis la base commune de `HEAD` et de la base du diff (plus bas), puis
  `gate-mutation` (`npm run test:mutation`, Stryker sur les scripts de `scripts/ci/` : le gate,
  l'audit npm et le garde-fou des fixtures dorées), `design-mutation`
  (`npm --prefix design run test:mutation`, Stryker sur les lignes des modules de `design/`
  changées depuis la même base), `style-mutation` (`npm --prefix style run test:mutation`,
  Stryker sur tout le JavaScript de `style/`) et
  `web-mutation` (`npm --prefix web run test:mutation`, Stryker sur les lignes de `web/src` et
  des scripts de `web/scripts` changées depuis la même base), puis `android-mutation`
  (`cargo xtask pitest`, Pitest sur les lignes Kotlin changées d'`android/core` et
  d'`android/strings` depuis la même base ; sa ligne donne le nombre de mutants testés,
  `PASS android-mutation (39 mutants tested)`, ou dit qu'aucune ligne n'a changé). Un
  fichier `.rs` non suivi par Git échappe à `git diff` : l'étape échoue alors en le nommant,
  d'où le `git add -N .` d'avant.
- La ligne de `design-mutation` et celle de `web-mutation` donnent le nombre de mutants testés :
  `PASS design-mutation (12 mutants tested)`, `PASS web-mutation (35 mutants tested)`. `verify`
  le lit dans la sortie du `mutate-diff.mjs` du couloir, sur la dernière ligne qui le dit
  (`mutate-diff: 12 mutants tested`), où qu'elle soit dans cette sortie. Des lignes changées qui
  ne portent aucun mutant donnent `(0 mutants tested)` : Stryker a tourné, et un vert sans
  mutant se voit. Sans ligne changée, elles disent `(nothing to mutate)`. Une sortie qui ne dit
  rien de tout ça échoue, comme le ferait un `stryker run` complet : `FAIL design-mutation (it
  did not say what it tested)`.
- Une étape de mutation dont le workflow filtre les chemins de ses PR (`on.pull_request.paths`)
  ne tourne que si le changement touche l'un d'eux, comme en CI. Sinon, sa ligne dit pourquoi :
  `SKIP gate-mutation: nothing under scripts/ci/**, … changed since <base>`. Un saut n'est pas
  un échec, et la ligne de fin le compte à part (`37 passed, 3 skipped, 0 failed`).
  - Les motifs sont lus dans le workflow au lancement (`xtask/src/path_filter.rs`), jamais
    recopiés. GitHub lit le workflow du commit de fusion : les motifs de l'arbre de travail
    comptent, et ceux de la branche amont aussi (`git show origin/main:<workflow>`). Si cette
    version ne se lit pas, l'étape tourne.
  - Le changement compte chaque chemin qui diffère de la base commune de l'étape `mutants`, dans
    l'arbre de travail, dans `HEAD` ou dans l'index. S'y ajoutent les fichiers montrés par
    `git add -N .` et les fichiers non suivis que Git n'ignore pas. Un changement défait dans
    l'arbre seul compte encore. Un renommage compte pour ses deux chemins.
  - Seul `on.pull_request` filtre. Si un autre déclencheur lance le workflow (`merge_group`,
    `push` sur une autre branche que `main`…), l'étape tourne et stderr dit lequel. Un lancement
    manuel (`workflow_dispatch`) et un `push` sur `main` seul ne tournent pas sur une PR : ils ne
    changent rien.
  - Deux formes de motif seulement, celles des workflows : un chemin exact et `<dossier>/**`.
    Une autre forme (`*` seul, `?`, `!`, des crochets…) fait échouer l'étape : on ne devine pas
    ce que ferait GitHub. Un chemin que Git n'écrirait pas aussi : `./` ou `/` au début, `//`,
    `/` à la fin, un nom `.` ou `..`, une espace à un bout.
  - Sans base (pas de `origin/main`), chaque étape tourne, et stderr dit pourquoi.
  - Sans `--mutants`, rien ne change : la batterie lance tout.
- La ligne de l'étape `mutants` donne le nombre de mutants testés, lu dans le résumé de
  cargo-mutants : `PASS mutants (12 mutants tested)`. Sans mutant, cargo-mutants n'écrit rien sur
  stdout, et la ligne dit `PASS mutants (0 mutants tested)` : un vert sans mutant se voit. S'il
  annonce des mutants (`Found 2 mutants to test`) sans écrire de résumé, comme le ferait une
  version au résumé changé, l'étape échoue.
- En CI, le job `rust mutants` lance la même étape seule : `cargo xtask mutants`. Il tourne sur
  chaque PR, comme tout `rust.yml`, qui n'a pas de filtre de chemins
  ([décision 0007](decisions/0007-coeur-no-std.md)). Sans ligne Rust changée, il passe avec 0
  mutant.
- La base du diff : en CI d'une PR, la branche où elle sera fusionnée (`GITHUB_BASE_REF`), et
  une PR empilée ne mute que ses propres lignes ; ailleurs, `origin/main`. La copie de Coder n'a
  que `origin/main` : une branche empilée y mute aussi les lignes de sa base, ce qui est plus
  strict. Si la base de la PR change, `ci-gate` refuse les contrôles de l'ancienne : rebase la
  branche et pousse.
- Les commandes écrivent leur sortie sur stderr ; stdout ne porte que les lignes de verdict.
- Il tourne dans Coder. Les étapes qui demandent macOS (l'app iOS et Muter) ne tournent que
  dans GitHub Actions, dans les jobs macOS de `ios.yml`.
- Les outils ont les mêmes versions dans Coder et dans la CI : le test `xtask/tests/ci_pins.rs`
  compare `.devcontainer/Dockerfile`, `rust-toolchain.toml` et les workflows
  ([décision 0004](decisions/0004-ci-sans-image-commune.md)).

Les commandes :

```
projet run --copy <id> 'cargo xtask verify'
```

```
projet run --copy <id> 'git add -N . && cargo xtask verify --mutants'
```

Les étapes en place :

| Étape | Ce qu'elle lance | Workflow |
|---|---|---|
| fmt | `cargo fmt --all --check` | `rust.yml` |
| clippy | `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | `rust.yml` |
| doc | `cargo doc --workspace --no-deps --all-features --locked` (lints rustdoc refusés dans `Cargo.toml`) | `rust.yml` |
| no-std | `cargo xtask no-std` : le cœur et ses dépendances, sans `std` et avec `-Funsafe_code`, pour chaque cible des apps, en dev et en release ([décision 0007](decisions/0007-coeur-no-std.md)) | `rust.yml` |
| tests | `cargo nextest run --workspace --all-features --locked --no-fail-fast` | `rust.yml` |
| doctests | `cargo test --workspace --doc --all-features --locked` | `rust.yml` |
| deny | `cargo deny --locked check` | `rust.yml` |
| audit | `cargo audit` | `rust.yml` |
| fuzz-check | `cargo xtask fuzz-check` : dans chaque `<couloir>/fuzz/`, chaque cible est un `[[bin]]` avec ses graines non vides, puis rustfmt, clippy, `cargo deny` avec le `deny.toml` de la racine et `cargo audit` sur son `Cargo.lock`, sur la toolchain stable ; une crate de fuzz ailleurs échoue ([décision 0008](decisions/0008-fuzz-avant-la-vague-1.md)). Les graines, un test de chaque couloir les rejoue (étape tests) | `rust.yml` |
| bindings | `cargo xtask bindings` : construit `schuss-ffi` et `schuss-wasm`, régénère leurs liaisons (uniffi-bindgen, wasm-bindgen) dans `target/bindings/` (le dossier cible de `cargo metadata`), appelle sous Node la colle JavaScript générée (`wasm/tests/glue.mjs`), et compare les liaisons octet pour octet à `ffi/bindings/` et `wasm/bindings/` ([décision 0009](decisions/0009-couloir-ffi.md)) | `ffi.yml` |
| wasm-tests | `cargo test -p schuss-wasm --target wasm32-unknown-unknown --locked`, sous Node | `ffi.yml` |
| ios, ios-sim | `cargo rustc -p schuss-ffi --lib --crate-type staticlib --target aarch64-apple-ios[-sim] --locked` | `ffi.yml` |
| npm | `npm ci --ignore-scripts` | `repo.yml` |
| commits | `npx --no -- commitlint --from <merge-base avec origin/main> --to HEAD --verbose` | `repo.yml` |
| repo-tests | `npm run test:repo` | `repo.yml` |
| actionlint | `actionlint` (avec shellcheck) | `repo.yml` |
| shellcheck | `shellcheck` sur chaque script de `scripts/`, nommé un par un | `repo.yml` |
| npm-audit | `node scripts/ci/npm-audit.mjs` : `npm audit --json --include=dev --offline=false --registry=https://registry.npmjs.org/`, puis la liste d'exceptions | `repo.yml` |
| mutants (`--mutants`) | `cargo mutants --in-diff target/mutants.diff --test-tool nextest --all-features --copy-vcs=true --cargo-arg=--locked` (la copie garde `.git`, que des tests de `xtask` lisent) | `rust.yml` (`cargo xtask mutants`) |
| gate-mutation (`--mutants`) | `npm run test:mutation` | `gate-mutation.yml` |
| design-npm | `npm --prefix design ci --ignore-scripts` : le lockfile du couloir design | `design.yml` |
| design-tests | `npm --prefix design test` : le contraste WCAG de chaque paire de `design/checks.json` dans les quatre palettes (Givre et Poudreuse, en clair et en sombre), l'écart CIEDE2000 entre l'accent et chaque piste en vision normale et en daltonisme simulé (Machado 2009), la génération des jetons ([décision 0010](decisions/0010-couloir-design.md)) | `design.yml` |
| design-dist | `npm --prefix design run check` : `design/dist/` est, octet pour octet, ce qu'écrit la génération, sans l'écraser | `design.yml` |
| design-audit | `node scripts/ci/npm-audit.mjs design` : l'audit de `npm-audit` sur `design/package-lock.json` | `design.yml` |
| design-mutation (`--mutants`) | `npm --prefix design run test:mutation` : `design/mutate-diff.mjs` donne à Stryker les lignes changées des modules de la racine de `design/` (`*.mjs`, sans la config de Stryker), et leurs nouveaux fichiers en entier ; sans ligne changée, il ne lance pas Stryker. Stryker ne teste que les mutants contenus en entier dans ces lignes : une instruction de plusieurs lignes dont une seule change n'est pas mutée, et des lignes seulement retirées ne mutent rien. Un diff sans ligne de module (des tests, la config de Stryker, `package.json`, des données) ne mute rien non plus. Un module dont le nom porte une virgule ou un caractère de motif (`*`, `?`, `[`, `]`, `{`, `}`, `!`, `\`) fait échouer l'étape : Stryker lirait autre chose que ce fichier. La mutation complète est `npm --prefix design run test:mutation:full`, que lance [la nuit](#la-nuit) | `design.yml`, sur une PR |
| style-npm | `npm --prefix style ci --ignore-scripts` : le lockfile du style de carte | `style.yml` |
| style-tests | `npm --prefix style test` : chaque style valide pour `@maplibre/maplibre-gl-style-spec`, ses couleurs toutes des jetons de `design/dist/`, la couleur et le pictogramme de chaque difficulté dans chaque convention, un rendu neutre pour le reste, le contraste des noms (AAA) et des pistes sur le fond, dans les quatre palettes ([décision 0016](decisions/0016-style-de-carte.md)) | `style.yml` |
| style-dist | `npm --prefix style run check` : `style/dist/` et `style/review.html` sont, octet pour octet, ce qu'écrit la génération | `style.yml` |
| style-audit | `node scripts/ci/npm-audit.mjs style` : l'audit de `npm-audit` sur `style/package-lock.json` | `style.yml` |
| style-mutation (`--mutants`) | `npm --prefix style run test:mutation` | `style.yml`, sur une PR |
| web-npm | `npm --prefix web ci --ignore-scripts` : le lockfile du couloir web | `web.yml` |
| web-format, web-lint, web-types | `npm --prefix web run format:check` (Prettier), `run lint` (ESLint avec les types, 0 avertissement), `run typecheck` (`tsc`) | `web.yml` |
| web-tests | `npm --prefix web test` : Vitest, sous jsdom, avec fast-check ([décision 0011](decisions/0011-couloir-web.md)) | `web.yml` |
| web-build | `npm --prefix web run build` : `vite build` | `web.yml` |
| web-e2e | `npm --prefix web run e2e` : `web/scripts/e2e.mjs` construit l'app (un build raté arrête l'étape), puis Playwright la teste, servie par `vite preview` sur un port libre de 127.0.0.1 propre à chaque lancement, sur ordinateur et sur mobile, en clair et en sombre, avec axe | `web.yml` |
| web-audit | `node scripts/ci/npm-audit.mjs web` : l'audit de `npm-audit` sur `web/package-lock.json` | `web.yml` |
| web-mutation (`--mutants`) | `npm --prefix web run test:mutation` | `web.yml`, sur une PR |
| android | `sh android/gradlew -p android --continue verify` : ktlint, Android Lint (avertissements en erreurs), les tests JVM (dont l'appel du cœur Rust de l'hôte par les liaisons Kotlin et JNA), les captures de Paparazzi des quatre palettes, le build debug avec son `.so` pour chaque ABI (`checkDebugApk`, avec `zipalign -c -P 16`), les tests instrumentés compilés, et `checkPatchedVersions` : chaque version corrigée d'un outil du build monte encore quelque chose ([décision 0013](decisions/0013-couloir-android.md)) | `android.yml` |
| android-audit | `osv-scanner scan source --recursive android` : les alertes publiées contre les dépendances des lockfiles de Gradle | `android.yml` |
| android-mutation (`--mutants`) | `cargo xtask pitest` : Pitest sur les lignes changées d'`android/core` et d'`android/strings` | `android.yml`, sur une PR |
| ios-format | `swift format lint --strict --recursive ios` : le format du Swift du couloir ios | `ios.yml` |
| ios-kit | `swift test --package-path ios/SchussKit -Xswiftc -warnings-as-errors`, avec `TZ=Pacific/Kiritimati` (en UTC, le test du fuseau échoue) : l'apparence, le style et l'état de la carte, l'enregistrement des positions, le baromètre et la génération des textes ([décision 0014](decisions/0014-couloir-ios.md)) | `ios.yml` |
| ios-shellcheck | `shellcheck` sur chaque script de `ios/scripts/`, nommé un par un : ceux que seuls les jobs macOS lancent | `ios.yml` |

Le test anti-divergence lit chaque workflow avec un parseur YAML (`xtask/src/workflow.rs`) et
n'admet que des listes fermées, à chaque niveau :
- les clés d'un workflow, d'un job, d'un pas et de `on.pull_request` : pas de `defaults`, de `if`
  sur un job, de `continue-on-error`, de `shell` ni de `working-directory` ;
- les variables d'environnement ;
- une seule condition de pas, `github.event_name == 'pull_request'`. Le contrôle des commits en
  a besoin, comme la mutation du diff : sur `main`, il n'y a ni plage de commits ni diff, et
  `verify` a toujours les deux. Le test l'admet sur n'importe quel pas. Les jobs de mutation
  (`rust mutants`, `ios mutation`) la mettent sur chacun de leurs pas : sur `main`, ils
  n'installent ni ne lancent rien, et un test le vérifie. Un envoi d'artefact
  (`upload-artifact`) peut aussi tourner sans condition, `always()` ou `failure()` : il ne
  lance rien et ne change aucun verdict. Le web garde le rapport d'un run rouge (`failure()`),
  iOS ses captures (`always()`), le détail d'un échec et son `.ipa` ;
- cinq actions (checkout, setup-node, install-action, rust-cache, upload-artifact), épinglées par
  commit, chacune avec une liste fermée d'entrées. Les valeurs qui touchent une commande sont
  fixées : un `tool` nomme une variable `CARGO_*` de la liste, `cache-dependency-path` le
  lockfile d'un couloir, un `path` d'artefact l'un des chemins de la liste, et `ci_pins` compare
  ces versions et celle de Node au Dockerfile ;
- trois blocs `run:` multilignes, aux textes exacts : l'installation d'actionlint et de
  shellcheck, celle de Swift pour Linux, et celle de shellcheck dans le job Linux de `ios.yml` ;
- dans les workflows android, `actions/cache` garde ce que Gradle télécharge, avec un chemin et
  une clé fixés, et setup-gradle lui laisse alors le home Gradle (`cache-provider: external`). Un
  bloc multiligne de plus, au texte exact, télécharge tout par `resolveDependencies` avant le
  build : c'est le seul pas retenté, trois fois au plus. `ci_pins` lance ce texte contre un
  `gradlew` qui échoue, et tient que les tests sur l'émulateur lancent Gradle avec `--offline` ;
- trois sortes de commandes d'une ligne hors des étapes : `rustup target add`, avec des cibles
  des apps (`xtask/src/no_std.rs`) seulement ; l'installation du navigateur de Playwright, mot
  pour mot (`PLAYWRIGHT_INSTALL`), dans `web.yml` seulement : elle installe des paquets système,
  et l'image Coder a le même navigateur, à la version de `@playwright/test` du lockfile
  (`ci_pins`) ; et dans un job macOS de `ios.yml` seulement, les six scripts de `ios/scripts/`
  de la liste `MACOS_ONLY` (`xtask/src/verify.rs`), que ni Linux ni Coder ne peuvent lancer.

Chaque commande d'une ligne, mot pour mot, est une étape, et chaque étape est une commande d'un
workflow, dans le même ordre. Un nouveau workflow doit être rejoué ou exclu avec sa raison.

### Les alertes de sécurité des dépendances

`cargo deny`, `cargo audit` et `npm-audit` échouent sur chaque alerte publiée contre une
dépendance, dès le niveau modéré pour npm. Une alerte se corrige d'abord : mise à jour, ou
`overrides` dans `package.json`, limité au paquet qui tire la version touchée. Un override
garde un test qui échoue dès que sa raison change (`scripts/tests/dependencies.test.mjs`, et
`design/tests/dependencies.test.mjs`, `style/tests/dependencies.test.mjs` et
`web/tests/dependencies.test.ts` pour les lockfiles de ces couloirs) : il part quand le paquet
demande enfin une version saine.

Quand aucune version corrigée n'existe, l'alerte entre dans la liste d'exceptions, avec sa
raison : ce qui est touché, pourquoi le risque est acceptable ici, et ce qu'on attend pour la
retirer.
- Rust : `deny.toml` et `.cargo/audit.toml`, avec la même raison dans les deux.
- npm : `scripts/ci/npm-audit-allow.json` (identifiant GHSA → raison), et
  `npm-audit-allow-<couloir>.json` pour le lockfile d'un couloir (`design`, `style`, `web`). Une
  exception sans raison, ou que npm ne signale plus, fait échouer l'audit : la liste ne garde
  que ce qui sert.

Les étapes prévues, qui s'ajoutent avec leurs couloirs :

| Étape | Ce qu'elle lance |
|---|---|
| generated | les textes générés sont à jour ; les liaisons et les jetons le sont déjà (`bindings`, `design-dist`) |

## La table : phase → technique → commande → contrôle

| Phase | Technique | Commande (prévue) | Contrôle |
|---|---|---|---|
| Avant prod | Unité, intégration, doctests | `cargo xtask verify` | bloquant |
| Avant prod | Propriétés : proptest dans `core/tests/properties.rs` et `pipeline/tests/properties.rs`, kotest-property dans `android/core`, fast-check sur le web | dans `verify` | bloquant |
| Avant prod | **Contrats gelés** : le format de paquet et l'API du cœur ont des fixtures dorées versionnées (`fixtures/golden/`, une par contrat et par version), intouchables comme le protocole v2 de LiveChat : `scripts/ci/golden.mjs` refuse qu'une PR modifie, supprime, renomme ou change le mode d'une fixture déjà sur `main`, ou qu'un attribut git en réécrive les octets, dans l'arbre final de la PR comme dans l'arbre de travail. **Parité** : les mêmes scénarios tournent en Rust, Swift, Kotlin et sur le web | dans `verify` et la CI iOS | bloquant |
| Avant prod | Fuzz des parseurs (GPX, paquet, GeoJSON) | `cargo xtask fuzz-check` et le test de chaque couloir qui rejoue ses graines, à chaque PR ; `cargo xtask fuzz --seconds 45` chaque nuit | `fuzz-check` et graines bloquants ; la nuit, un signal |
| Avant prod | Mutation du diff : cargo-mutants (Rust), Pitest sur `android/core` et `android/strings`, Stryker (web, design), Muter (iOS, macOS) | `cargo xtask verify --mutants` ; Muter en CI macOS | PR bloquante, zéro manqué non justifié |
| Avant prod | Mutation par zone, la nuit, mesurée contre `scripts/mutants-baseline.json` (`caught_pct`, `min_mutants` comme plancher, zone « provisoire » avant sa première mesure) | nightly | score ≥ baseline |
| Avant prod | Interface : Playwright de bout en bout (web) ; émulateur Android à chaque PR, sur la version la plus ancienne prise en charge et une récente ; XCUITest sur simulateur ; captures (Paparazzi, swift-snapshot-testing) en clair et en sombre | CI | bloquant |
| Avant prod | Exploration au hasard du web avec Bombadil, comme LiveChat | CI | avertissement |
| Avant prod | Accessibilité : axe sur le web, Accessibility Test Framework sur Android, audit XCUITest sur iOS ; zones tactiles d'au moins 56 pt sur les écrans de suivi et de SOS | CI | bloquant |
| Test | Budgets chiffrés : itinéraire sur Les 3 Vallées < 50 ms, découpage d'une journée < 200 ms, paquet < 30 Mo. Au jalon 5, la charge du serveur et ses p95 | `cargo xtask bench` ; au J5 `cargo xtask loadtest` | lignes PASS/FAIL, jamais de PASS sans échantillon |
| Test | **Arrêt brutal**, comme le `kill_recover` de LiveChat : on tue l'enregistrement d'une trace en plein vol, puis on le relance. Chaque point confirmé doit être retrouvé dans le journal du cœur. Au jalon 5, la même chose pour le serveur | dans `verify` | bloquant |
| Déploiement | Canary (jalon 5) | — | go explicite de l'utilisateur |
| Transverse | Revue adversariale | agent indépendant | chaque PR, plus les revues A et B de chaque jalon |

## La nuit

Comme dans LiveChat, la nightly ne bloque **jamais** un merge. Un rouge se documente, se
justifie ou se corrige.
- Le fuzz, en place : `nightly.yml` lance `cargo xtask fuzz --seconds 45`, chaque cible de chaque
  `<couloir>/fuzz/` pendant 45 s depuis ses graines, sur la nightly épinglée. Les entrées d'un
  crash partent en artefact ; chaque crash devient une graine et un test de son couloir.
- La mutation complète de `design/`, en place : le job `night design mutation` de `nightly.yml`
  lance `npm --prefix design run test:mutation:full`, Stryker sur tout le JavaScript de la racine
  du couloir, dont une PR ne mute que les lignes changées. Il a son propre job : un fuzz rouge ne
  le cache pas. Son journal nomme chaque mutant manqué, qui se tue par un test ou se justifie à
  côté du code. Mesuré à la main sur le runner : 1 474 mutants en 51 min 30, pour un délai de 90
  minutes. GitHub lance la nuit avec des heures de retard sur son horaire de 02:30 UTC.
- La mutation par zone, contre la baseline.
- Les tests ignorés sont inventoriés dans un manifeste, et un test de garde le confronte aux
  `#[ignore]` réels.
- Un autre test de garde vérifie que la matrice de mutation et la baseline restent cohérentes.
- Les budgets chiffrés et les builds complets iOS et Android.

## Spécifique à Schuss

**Les invariants à tester par propriétés**
- Itinéraires :
  - jamais au-dessus du niveau maximal ;
  - on ne monte que par une remontée ;
  - le chemin est continu ;
  - sur de petits graphes au hasard, même résultat qu'une recherche exhaustive ;
  - une destination inatteignable donne « pas d'itinéraire », jamais un plantage.
- Traces :
  - chaque point appartient à un seul segment ;
  - la distance totale est la somme des segments ;
  - le dénivelé négatif est positif ou nul ;
  - la vitesse max est au moins égale à la vitesse moyenne ;
  - lire un GPX qu'on vient d'écrire redonne la même trace.
- Géométrie : distances positives et symétriques, inégalité triangulaire.
- Paquets : décoder ce qu'on a encodé redonne l'original, et chaque extrémité de piste est
  reliée à un nœud.

**Le terrain** : chaque jalon a sa liste d'essais sur appareil. Les traces de l'utilisateur,
anonymisées et avec son accord, deviennent des fixtures, et chaque bug trouvé sur les pistes
devient un test.

## Mutants justifiés

Un couloir justifie ses mutants à côté de son code, jamais ici
([décision 0006](decisions/0006-ouverture-des-couloirs.md)) : un commentaire donne la catégorie
et le risque résiduel, juste au-dessus de ce qui écarte le mutant dans l'outil
(`#[mutants::skip]` en Rust, `// Stryker disable next-line` en TypeScript, `// muter:disable` en
Swift, `// Pitest disable next-line` en Kotlin).

En Kotlin, la seule forme admise est `// Pitest disable next-line <Mutateur>: <raison>`, seule sur
sa ligne, juste au-dessus de la ligne de code du mutant. Le mutateur est la fin de son nom dans
le rapport de Pitest (`NegateConditionalsMutator`, `RemoveConditionalMutator_EQUAL_ELSE`…) et la
raison contient au moins une lettre. `cargo xtask pitest` lit ces commentaires dans chaque fichier
changé : il ne laisse passer que le mutant non détecté de ce mutateur sur cette ligne, et échoue
sur une directive qu'il ne sait pas lire et sur une qui ne couvre plus aucun mutant survivant. Il
ferme aussi les autres portes de Pitest, avant de lancer Gradle :
- un `build.gradle.kts` d'`android/` n'a ni `excludedMethods`, ni `excludedClasses`, ni
  `avoidCallsTo` ; Pitest ne s'y configure que dans le bloc `pitest { }` de `core` et de
  `strings`, avec des réglages qui ne cachent rien, `targetClasses` et `mutators` tels que le
  couloir les a fixés ;
- aucune source de `core` ou de `strings` ne porte `@Generated`, `@DoNotMutate` ou
  `@CoverageIgnore`, que Pitest ne mute pas.

Il échoue enfin sur un fichier changé qui n'a aucun mutant, hors de portée de Pitest, et juge
aussi les mutants que Kotlin numérote après la dernière ligne d'un fichier changé (le code qu'il
recopie des fonctions `inline`).

En JavaScript et en TypeScript, la seule forme admise est `// Stryker disable next-line
<Mutateur>: <raison>`, seule sur sa ligne, chaque mutateur un de ceux de Stryker (pas `all`, en
aucune casse) et une raison qui contient au moins une lettre. `scripts/ci/stryker-directives.mjs`
lit les commentaires de chaque script et source du dépôt (suivis par git ou non ignorés) avec
Babel, l'analyseur de Stryker, avec les options de ses analyseurs. Il refuse tout le reste :
`disable all`, un `disable` sans `next-line` (valable jusqu'à la fin du fichier), `restore`, une
directive dans un commentaire bloc ou après du code, une directive sans raison, un fichier que
Babel ne sait pas lire, et toute directive dans un fichier HTML, Vue ou Svelte. Il ferme aussi les
autres portes de Stryker :
- une config de Stryker n'a que des options qui ne peuvent pas cacher de mutant (pas de
  `mutator.excludedMutations`, d'`ignorers`, de `dryRunOnly`…), casse sous 100, ne charge que
  les runners et checkers de Stryker, et n'exclut de `mutate` qu'une config de Stryker ;
- un script de `package.json` qui lance Stryker est `stryker run`, sans option ;
- rien ne configure Babel (fichier de config ou clé `babel`), qui changerait ce que lit Stryker.

Un couloir qui lance Stryker par son propre script (le web et le design, avec `--mutate` sur les
lignes changées) teste ce script lui-même. Le test du garde,
`scripts/ci/tests/stryker-directives.test.mjs`, tourne dans `repo-tests` et dans les contrôles du
dépôt en CI. Sans lui, une seule ligne `// Stryker disable all` cachait des mutants et donnait
quand même un score de 100 %.

Cette section ne garde que les mutants de l'orchestrateur (`xtask/`, `scripts/`). Format d'une
entrée : `fichier:ligne` — mutant — catégorie (équivalent, hors contrat…) — risque résiduel. Le
mutant est aussi écarté dans l'outil, sans quoi l'étape le compte comme manqué :
- en JavaScript, la ligne porte un commentaire `// Stryker disable next-line <mutateur>:
  <raison>` ;
- en Rust, `.cargo/mutants.toml` reçoit une entrée `exclude_re` qui ne décrit que ce mutant,
  avec un commentaire qui renvoie à cette section. Aucune n'existe encore ;
- pour le schéma du paquet, que `scripts/tests/bundle-schema-mutation.test.mjs` mute contrainte
  par contrainte, la liste `EQUIVALENT` de ce test reçoit le mutant et sa raison. Elle en a
  cinq : le type de la racine, `format` et `format_version`, que le lecteur vérifie avant le
  schéma.

- `scripts/ci/gate.mjs:117` (lecture du corps d'une réponse en erreur, `.catch(() => '')`) —
  ArrowFunction `() => undefined` — équivalent : un corps `undefined` est faux comme `''`, et
  `/rate limit/i` ne le reconnaît pas plus que `''` — aucun risque.
