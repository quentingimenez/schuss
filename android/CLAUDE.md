# Couloir android

Ces consignes complètent le [`CLAUDE.md`](../CLAUDE.md) de la racine. Le couloir android possède
`android/`, et rien d'autre. Ses choix et leurs raisons sont dans la
[décision 0013](../docs/decisions/0013-couloir-android.md).

## Ce que c'est

Un build Gradle en Kotlin DSL. Les versions exactes sont dans `gradle/libs.versions.toml`. Le
wrapper est vérifié par sa somme, et chaque dépendance est verrouillée (`*.lockfile`) et vérifiée
(`gradle/verification-metadata.xml`). Il a quatre modules :
- `core/` : la logique, en Kotlin sans Android. `appearance()` choisit l'apparence (Givre ou
  Poudreuse, clair ou sombre) depuis la préférence enregistrée et le mode du système, et
  `Palettes.of()` la palette de cette apparence.
- `strings/` : le générateur des ressources, en Kotlin sans Android. À chaque build, il fait
  `values/strings.xml` depuis `strings/fr.json`, et la couleur de la fenêtre
  (`values/colors.xml` et `values-night/colors.xml`, le fond de Givre) depuis
  `design/dist/SchussTokens.kt`. Ces fichiers ne sont jamais committés.
- `bindings/` : les liaisons Kotlin du cœur Rust (`ffi/bindings/kotlin`, écrites par le couloir
  ffi), compilées telles quelles. Son test JVM appelle par JNA le cœur de l'hôte
  (`target/debug/libschuss_ffi.so`) : toute la chaîne, sans émulateur.
- `app/` : les vues Compose, sans logique. `MainActivity` et la coquille (`Shell.kt`).
  `design/dist/SchussTokens.kt` est compilé comme une source, jamais copié.
  `libschuss_ffi.so` est construit par cargo-ndk à chaque build, pour arm64-v8a et x86_64.

## Ce qu'il lit sans y toucher

`strings/fr.json`, `design/dist/SchussTokens.kt`, `ffi/bindings/kotlin/`, le Rust de `ffi/` et
de `core/` qu'il compile, `contracts/`, et `docs/specs/`. Un changement de ces fichiers se demande
dans le rapport de fin.

## Les règles du couloir

- **Les textes viennent seulement de `strings/fr.json`.** Une vue les lit par
  `stringResource(R.string.<clé>)`, où chaque point de la clé devient `_` (`app.name` donne
  `app_name`). Aucun texte n'est écrit dans une vue, une ressource ou le manifeste. Un texte
  manque : demande-le.
- **Les couleurs viennent seulement de `SchussTokens`**, par la `SchussPalette` du thème. Pas de
  `Color(…)` écrite dans `app/src`, pas de couleur écrite dans les ressources : la seule,
  `window_background`, que le système peint avant la première image de Compose et sous l'écran
  de démarrage, est générée depuis `SchussTokens.kt`.
- **La logique va dans `core/`, sans Android.** C'est un module JVM, donc le compilateur refuse
  un import d'Android. Ce qui vient du système (mode sombre, préférences) arrive en paramètre.
  Les vues appellent `core/` et dessinent.
- **Aucun réseau dans les tests** : ni dans les tests JVM, ni dans Paparazzi, ni sur
  l'émulateur. Lint ne cherche pas en ligne s'il existe de nouvelles versions.
- **Une dépendance a une version exacte dans le catalogue**, jamais de version dynamique. Après
  un changement, écris de nouveau les lockfiles et les sommes (voir « Commandes »).
- **Une alerte d'OSV-Scanner se corrige par une version corrigée**, jamais par une liste
  d'exceptions. Une dépendance du catalogue se monte dans le catalogue. Une dépendance d'un
  outil du build (AGP, Lint, Paparazzi, ktlint…) se monte dans `patchedVersions`, dans
  `settings.gradle.kts`, avec ses alertes en commentaire. La tâche `checkPatchedVersions`, dans
  `verify`, échoue quand une de ces versions ne monte plus rien : retire-la alors. Si une version
  corrigée casse un outil, arrête-toi et demande.
- **Pitest mute les lignes changées de `core/` et `strings/`**, avec les mutateurs `STRONGER`,
  `REMOVE_SWITCH` et `NON_VOID_METHOD_CALLS`. Chaque mutant manqué est tué par un test, ou
  justifié juste au-dessus de sa ligne par
  `// Pitest disable next-line <Mutateur>: <catégorie et risque résiduel>`
  ([vérification](../docs/verification.md#mutants-justifiés)). Rien d'autre ne l'écarte :
  `cargo xtask pitest` refuse `excludedMethods`, `excludedClasses`, `avoidCallsTo`, un autre
  `targetClasses` ou d'autres mutateurs, et `@Generated`, `@DoNotMutate` ou `@CoverageIgnore`.
  Aucun mutant n'est justifié aujourd'hui.
- **Une seule ligne de crédit sur la carte**, dessinée par l'app : l'`attribution` du paquet
  ouvert, sinon `map.attribution`. Elle est toujours visible, sans geste, et ouvre la page de
  copyright d'OpenStreetMap. Le bouton d'attribution et le logo de MapLibre restent cachés
  ([décision 0020](../docs/decisions/0020-credit-de-la-carte.md)).
- **Un build debug seulement**, sans clé de signature.
- **Rien n'est écrit dans le home de l'espace**, sauf dans `~/.gradle`. JNA écrit dans
  `bindings/build/`.
- Il te manque une étape, un outil ou un changement de contrat : arrête-toi et demande-le.

## Commandes

Dans Coder, depuis le worktree de la tâche, avec ta propre copie :
- pendant le travail : `projet run --copy <id> 'sh android/gradlew -p android verify'`, ou une
  seule tâche (`:core:test`) ;
- les captures, après un changement voulu de l'écran :
  `projet run --copy <id> 'sh android/gradlew -p android :app:recordPaparazziDebug'`. Ramène
  ensuite `android/app/src/test/snapshots/` par `scp`, depuis le chemin de copie que
  `projet run` affiche, et regarde chaque image avant de la committer ;
- la mutation : `projet run --copy <id> 'git add -N . && cargo xtask pitest'` ;
- après un changement de version, depuis un home Gradle vide, comme la CI (le cache partagé de
  l'espace sauterait des métadonnées que la CI télécharge, et leurs sommes manqueraient), et sans
  l'ancien `gradle/verification-metadata.xml` (il garderait les sommes des anciennes versions) :
  `projet run --copy <id> 'rm -rf /tmp/gh-<id> android/gradle/verification-metadata.xml &&
  GRADLE_USER_HOME=/tmp/gh-<id> sh android/gradlew -p android --write-locks
  --write-verification-metadata sha256 resolveDependencies verify pitest
  :app:assembleDebugAndroidTest'`, puis ramène les `*.lockfile` et
  `gradle/verification-metadata.xml`. Arrête ensuite le daemon de ce home (`--stop`, avec le même
  `GRADLE_USER_HOME`) et efface `/tmp/gh-<id>` ;
- avant la PR : `projet run --copy <id> 'cargo xtask verify'`, puis
  `projet run --copy <id> 'git add -N . && cargo xtask verify --mutants'`.

`verify` rejoue `.github/workflows/android.yml` : `android` (la tâche `verify` de Gradle : ktlint,
Android Lint avec les avertissements en erreurs, les tests JVM, Paparazzi, le build debug,
`checkDebugApk`, les tests instrumentés compilés et `checkPatchedVersions`),
`android-audit` (OSV-Scanner sur les lockfiles), et avec `--mutants`, `android-mutation`.

## Ce qui ne tourne que dans la CI

L'espace Coder n'a pas KVM, donc pas d'émulateur. `.github/workflows/android-emulator.yml` lance
les tests instrumentés (`app/src/androidTest`) sur l'API 26 (minSdk) et l'API 37.0 (targetSdk,
dont c'est la seule image système) : en clair, puis en sombre, avec l'Accessibility Test
Framework. Lis ses journaux avec `gh`. Sous Windows, l'utilisateur peut aussi lancer l'émulateur
([décision 0003](../docs/decisions/0003-essais-android-sur-emulateur.md)).

L'API 26 démarre à froid. Chargée depuis son instantané, elle perdait son system_server juste
après le démarrage, une fois sur deux environ, et le job restait bloqué jusqu'à son délai (#37).
L'API 37.0 démarre depuis son instantané. L'étape des tests a un délai de 15 minutes, et sa
dernière ligne arrête `crashpad_handler`, qui pouvait retenir l'émulateur après son arrêt.
`xtask` fige ces options.

## Tests

- `core/` et `strings/` : JUnit Jupiter et kotest-property. Une valeur frontière épinglée par
  façon de se tromper. Les tests de `strings/` lisent `strings/fr.json` sur leur classpath,
  jamais recopié.
- `bindings/` : JUnit Jupiter, sur le cœur de l'hôte. La version attendue se lit dans le
  `Cargo.toml` de la racine.
- `app/src/test` : JUnit 4, avec la palette de chaque apparence, le manifeste fusionné et les
  règles de sauvegarde (rien ne quitte le téléphone), la couleur de la fenêtre, et les captures
  de Paparazzi (`src/test/snapshots/`) des quatre palettes.
- `app/src/androidTest` : sur l'émulateur, dans la CI seulement. `verify` les compile. La
  version attendue à l'écran vient du `Cargo.toml` de la racine, par l'argument `coreVersion`
  que le build donne au runner.
