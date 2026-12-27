# Couloir android

Ces consignes complètent le [`CLAUDE.md`](../CLAUDE.md) de la racine. Le couloir android possède
`android/`, et rien d'autre. Ses choix et leurs raisons sont dans la
[décision 0013](../docs/decisions/0013-couloir-android.md).

## Ce que c'est

Un build Gradle en Kotlin DSL. Les versions exactes sont dans `gradle/libs.versions.toml`. Le
wrapper est vérifié par sa somme, et chaque dépendance est verrouillée (`*.lockfile`) et vérifiée
(`gradle/verification-metadata.xml`). Il a quatre modules :
- `core/` : la logique, en Kotlin sans Android :
  - l'apparence : `appearance()` choisit Givre ou Poudreuse, clair ou sombre, depuis la
    préférence enregistrée et le mode du système, et `Palettes.of()` la palette de cette
    apparence ;
  - la carte : `styleFile()` et `styleToLoad()` (le style de `style/dist/` de l'apparence, avec
    les glyphes de l'app, ou rien quand il ne se lit pas), `MapState` (la carte charge, est
    prête ou a échoué), `MapFrames` ([l'image perdue](#limage-perdue-et-mapframes)) et
    `freesMapMemory()` (à quels niveaux d'alerte du système la carte libère sa mémoire) ;
  - l'enregistrement ([spec](../docs/specs/enregistrement.md)) : convertir une position, la
    filtrer, l'écrire, relire et résumer un enregistrement, et l'état du baromètre.
    `RecordingSession` fait chaque appel d'un enregistrement sur un seul fil à elle, et publie
    des copies de son état. Le `publish` que l'app lui donne ne doit attendre personne, ni
    appeler `close`, ni lever : rien d'autre que cette règle ne l'empêche. Rien dans
    `app/` n'appelle encore l'enregistrement ni le baromètre (#32).
- `strings/` : le générateur des ressources, en Kotlin sans Android. À chaque build, il fait
  `values/strings.xml` depuis `strings/fr.json`, et la couleur de la fenêtre
  (`values/colors.xml` et `values-night/colors.xml`, le fond de Givre) depuis
  `design/dist/SchussTokens.kt`. Ces fichiers ne sont jamais committés.
- `bindings/` : les liaisons Kotlin du cœur Rust (`ffi/bindings/kotlin`, écrites par le couloir
  ffi), compilées telles quelles. Son test JVM appelle par JNA le cœur de l'hôte
  (`target/debug/libschuss_ffi.so`) : toute la chaîne, sans émulateur.
- `app/` : les vues Compose, sans logique. `MainActivity`, son écran (`MapScreen.kt`), la
  coquille (`Shell.kt`) et la carte (`StyledMap.kt`) : MapLibre Native Android 13.8.1, dans son
  build pour OpenGL ES (`android-sdk-opengl`).
  `design/dist/SchussTokens.kt` est compilé comme une source, jamais copié, et `style/dist/`
  entre tel quel dans les assets.
  `libschuss_ffi.so` est construit par cargo-ndk à chaque build, pour arm64-v8a et x86_64.

## Ce qu'il lit sans y toucher

`strings/fr.json`, `design/dist/SchussTokens.kt`, `style/dist/`, `ffi/bindings/kotlin/`, le Rust
de `ffi/` et de `core/` qu'il compile, la version du cœur dans le `Cargo.toml` de la racine,
`contracts/`, et `docs/specs/`. Un changement de ces fichiers se demande dans le rapport de fin.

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
- **Un mutant équivalent s'évite d'abord, et se justifie dans le couloir.**
  - `core` et `strings` se compilent sans les contrôles de nul que Kotlin ajoute pour les
    appelants Java (`-Xno-param-assertions`, `-Xno-call-assertions`,
    `-Xno-receiver-assertions`) : en retirer un donnait un mutant qu'aucun test Kotlin ne voit.
  - Pitest ne mute pas `app/`. Une décision laissée dans une vue n'a aucun mutant : elle va
    dans `core`, comme `MapFrames`.
  - Celui qui reste se justifie au-dessus de sa ligne, par la directive, jamais dans
    `docs/verification.md`. Le nom du mutateur se lit dans
    `android/<module>/build/reports/pitest/mutations.csv`. Plusieurs directives de suite
    justifient plusieurs mutants de la même ligne.
- **Une seule ligne de crédit sur la carte**, dessinée par l'app : l'`attribution` du paquet
  ouvert, sinon `map.attribution`. Elle est visible sans geste tant que la carte l'est, et
  ouvre la page de copyright d'OpenStreetMap. Le logo et le bouton d'attribution de MapLibre
  restent cachés ([décision 0020](../docs/decisions/0020-credit-de-la-carte.md)) ; sa boussole
  l'est aussi ([ce que la carte montre](#ce-que-la-carte-montre)).
- **Un build debug seulement**, sans clé de signature.
- **Rien n'est écrit dans le home de l'espace**, sauf dans `~/.gradle`. JNA écrit dans
  `bindings/build/`.
- Il te manque une étape, un outil ou un changement de contrat : arrête-toi et demande-le.

## Ce que la carte montre

`StyledMap.kt` demande à MapLibre une carte sans son logo, sans son bouton d'attribution et
sans sa boussole, dont la description est en anglais. Il reste à l'écran ce que l'app dessine :
- la carte sur tout l'écran, dans le style de Givre de `style/dist/`, clair ou sombre selon le
  système : aucune préférence n'est encore enregistrée. Les sources des styles sont vides : la
  carte est son fond, la couleur `mapBase` de la palette ;
- tant qu'elle charge, MapLibre couvre sa vue de cette même couleur (`foregroundLoadColor`), à
  la place de son gris clair ;
- sa vue est décrite par `map.title` ;
- par-dessus, la coquille : le nom de l'app, `map.loading` tant que la carte charge, et la
  version du cœur ;
- le crédit, dans le coin du bas : toujours `map.attribution` aujourd'hui, car l'app n'ouvre
  aucun paquet. Un toucher ouvre la licence ; sur un téléphone où aucune app ne l'ouvre, il
  n'ouvre rien. Plus large que l'écran, le crédit passe à la ligne. Il ne prend à la carte que
  la hauteur de la plus petite cible tactile ;
- une fois la carte en échec, parce que son style ne se lit pas ou que MapLibre ne le charge
  pas : ni carte ni crédit, et `map.failed` à leur place.

L'app n'a pas la permission `INTERNET` : le manifeste retire celle que la bibliothèque de
MapLibre apporte, et `NoNetworkTest` le lit dans le manifeste fusionné.

Sur les émulateurs de la CI, `MapTest` tient que chaque texte et chaque description à l'écran
vient de `strings/fr.json`, que le crédit y est une seule fois et qu'aucune image n'est posée
sur la carte. `MapLibreTest` lit dans les objets de MapLibre que les trois ornements sont
coupés. Le style que MapLibre refuse n'a pas de test (#140). Rien n'a tourné sur un téléphone.

## L'image perdue et `MapFrames`

MapLibre couvre sa vue jusqu'à la troisième image finie une fois le style chargé. Il ne
redemande aucune image après une image ratée, et n'en dessine aucune au repos : une carte qui
perd une image reste couverte. Sur l'émulateur de l'API 26, c'est arrivé dans 28 lancements sur
210 (les mesures et la cause sont dans la PR #99, fermée sans merge).

La parade est une décision de `core`, `MapFrames` :
- une carte peut dessiner quand son style est chargé, sa vue attachée et son activité
  démarrée ;
- chaque fois que l'un des trois arrive ou revient, la vue demande une image toutes les 50 ms
  tant que MapLibre la couvre, 40 fois au plus ;
- une fois découverte, ou ses 40 images demandées, elle ne demande plus rien tant qu'aucun des
  trois ne revient : les demandes finissent toujours ;
- une carte relâchée ne reçoit plus rien : demander une image à une carte détruite arrête
  l'app.

La vue ne compte rien et ne décide rien. Voici ce qu'elle doit à `MapFrames`, et que `Frames`
tient dans `StyledMap.kt` :
- elle dit chaque chose qui lui arrive (`FramesEvent`), avec « couverte ou non », lu sur le
  premier plan de la vue de MapLibre (`view.foreground`). Elle ne dit jamais « image finie » ;
- quand la réponse `wakeInMs` n'est pas nulle, elle demande une image à sa carte, attend ce
  temps, puis dit `WOKEN` : une fois, et une seule ;
- elle n'annule jamais son attente, même activité arrêtée ou vue détachée. Pas de
  `removeCallbacks` : une attente annulée laisserait la carte couverte pour de bon ;
- elle dit `RELEASED` avant de détruire sa carte.

Qui tient quoi :
- les décisions : `MapFramesTest`, sur la JVM, et Pitest ;
- la vue : `FirstFramesTest`, sur les émulateurs de la CI. Pour voir les demandes, il recouvre
  la vue après chaque image, comme une image ratée la laisse, et compte les images qui
  finissent ;
- rien sur émulateur ne tient trois événements : retirer `DETACHED`, `STOPPED` ou `RELEASED`
  de la vue n'y fait rougir aucun test (#140). Seuls les tests JVM de `MapFrames` les tiennent.

Un changement de `Frames` se prouve par un sabotage sur les émulateurs
([vérification](../docs/verification.md#les-preuves-sur-appareil-par-sabotage-dans-la-ci)).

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
après le démarrage, dans deux runs sur trois le 18 décembre 2026, et le job restait bloqué
jusqu'à son délai (#37).
L'API 37.0 démarre depuis son instantané. L'étape des tests a un délai de 15 minutes, et sa
dernière ligne arrête `crashpad_handler`, qui pouvait retenir l'émulateur après son arrêt.
`xtask` fige ces options.

Les jobs `android` et `android emulator` téléchargent d'abord tout ce que Gradle lit, par
`resolveDependencies`, dans une étape à part : la seule que la CI retente, trois fois au plus,
car Maven Central refuse parfois un téléchargement (#40). Un cache garde ces modules. Les tests
sur l'émulateur lancent ensuite Gradle avec `--offline` : s'ils échouent sur « No cached version
available for offline mode », `resolveDependencies` ne télécharge pas ce module. Fais-le-lui
résoudre ; ne retire pas `--offline`.

## Tests

- `core/` et `strings/` : JUnit Jupiter et kotest-property. Une valeur frontière épinglée par
  façon de se tromper. Les tests de `strings/` lisent `strings/fr.json` sur leur classpath,
  jamais recopié ; ceux de `core/` y lisent les styles de `style/dist/`, et ceux de
  l'enregistrement écrivent dans un dossier temporaire (`@TempDir`).
- `bindings/` : JUnit Jupiter, sur le cœur de l'hôte. La version attendue se lit dans le
  `Cargo.toml` de la racine.
- `app/src/test` : JUnit 4, avec la palette de chaque apparence, le manifeste fusionné et les
  règles de sauvegarde (rien ne quitte le téléphone), le manifeste sans permission `INTERNET`,
  la couleur de la fenêtre, les styles des assets (ceux de `style/dist/`, tels quels), le texte
  de chaque état de la carte, et les captures de Paparazzi (`src/test/snapshots/`) : la
  coquille dans les quatre palettes et les trois états de la carte, et avec un texte deux fois
  plus grand. Paparazzi ne dessine pas la carte de MapLibre : la couleur `mapBase` tient sa
  place.
- `app/src/androidTest` : sur l'émulateur, dans la CI seulement. `verify` les compile. Ils
  tiennent la coquille et ses états, la carte (`MapTest`, `MapLibreTest`, `FirstFramesTest`) et
  l'absence de sauvegarde. La version attendue à l'écran vient du `Cargo.toml` de la racine,
  par l'argument `coreVersion` que le build donne au runner.
