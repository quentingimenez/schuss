# 0013 : l'ouverture du couloir android

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

Android est l'une des deux apps natives ([architecture](../architecture.md)). Sa PR d'ouverture
([décisions 0006](0006-ouverture-des-couloirs.md) et [0012](0012-ouverture-parallele-des-apps.md))
pose le squelette, de vrais tests et toutes ses étapes de CI, avant la vague 1. Elle lit trois
contrats : les textes (`strings/fr.json`), les jetons (`design/dist/SchussTokens.kt`,
[décision 0010](0010-couloir-design.md)) et les liaisons Kotlin du cœur
(`ffi/bindings/kotlin`, [décision 0009](0009-couloir-ffi.md)).

## Choix

**Gradle en Kotlin DSL, tout épinglé.** Les versions exactes sont dans
`android/gradle/libs.versions.toml`. Le wrapper télécharge Gradle et vérifie sa somme
(`distributionSha256Sum`) ; la CI valide en plus le jar du wrapper. Chaque configuration est
verrouillée en mode strict (`*.lockfile`, ceux du buildscript et des settings compris), et
`gradle/verification-metadata.xml` vérifie la somme SHA-256 de chaque artefact. Ces sommes
s'écrivent depuis un home Gradle vide, comme celui de la CI : le cache partagé de l'espace Coder
saute des métadonnées que la CI télécharge, et leurs sommes manqueraient. Les dépôts sont
fixés dans `settings.gradle.kts` : Google, limité à `com.android`, `com.google` et `androidx`,
Maven Central, et pour les plugins seulement, le portail des plugins de Gradle ; aucun module
n'ajoute le sien. `android.builder.sdkDownload=false` : un paquet du SDK qui manque fait échouer
le build au lieu d'être téléchargé.

**Les outils du build montés à une version corrigée.** OSV-Scanner lit tous les lockfiles, les
outils du build compris. Il y trouvait des alertes, dont des critiques, dans les dépendances
d'AGP, de Lint, du layoutlib de Paparazzi, de ktlint et de l'Accessibility Test Framework :
logback, Guava, commons-lang3, httpclient, Bouncy Castle, jsoup, jose4j et jdom2. Aucune n'est
dans l'app. On les corrige au lieu de les ignorer : `patchedVersions`, dans
`settings.gradle.kts`, monte chacune à sa version corrigée quand un outil en demande une plus
ancienne, dans chaque configuration et chaque classpath du buildscript, avec ses alertes en
commentaire. Un module qu'un module monté amène à sa propre version (logback-core, httpclient,
bcutil) n'y est pas. La tâche `checkPatchedVersions`, dans `verify`, échoue quand une de ces
versions ne monte plus rien : un outil la demande alors de lui-même, et on la retire. Si on
retire une version encore utile, les lockfiles écrits de nouveau reprennent la version de
l'outil, et `android-audit` échoue ; si on en garde une inutile, `checkPatchedVersions` échoue.

**Quatre modules.**
- `core` : la logique, un module JVM sans Android. À l'ouverture, `appearance()`, le choix de la
  palette, comme `theme.ts` sur le web ([décision 0011](0011-couloir-web.md)) : Givre par
  défaut, dans le schéma du système ; une préférence enregistrée l'emporte champ par champ ; une
  valeur inconnue est ignorée. Le stockage viendra avec les réglages.
- `strings` : le générateur de `values/strings.xml` depuis `strings/fr.json`, à chaque build.
  Le fichier n'est jamais committé.
- `bindings` : les liaisons Kotlin de `ffi/bindings/kotlin`, compilées sans copie.
- `app` : les vues Compose, sans logique.

**minSdk 26, targetSdk 37, compileSdk 37.2.**
- minSdk 26 (Android 8.0) : `java.time` sans désucrage, pour les fuseaux des stations, et le
  client de Health Connect, qui demande 26. L'app ne livre que les ABI 64 bits : arm64-v8a et
  x86_64. C'est l'API de l'émulateur le plus ancien de la CI.
- compileSdk 37.2 : la dernière API stable. Compose 1.13 (BOM 2026.12.00) demande 37.1 au moins.
- targetSdk 37. L'émulateur récent tourne sur 37.0 : Google ne publie d'image système que pour
  la première version d'une API. `ci_pins` vérifie que l'émulateur suit minSdk et targetSdk.
- build-tools 36.0.0 et NDK r28c (28.2.13676358) : les versions par défaut d'AGP 9.5.3, celles
  avec lesquelles il est testé.

**JDK 21, pas 25.** Les deux sont des LTS. La 21 est celle que Paparazzi (layoutlib) et Pitest
prennent en charge. Kotlin et Java compilent pour Java 17.

**Les textes, générés au build.** Chaque clé devient une ressource ; ses points deviennent des
`_` (`app.name` donne `R.string.app_name`). La valeur est entre guillemets, ce qui garde ses
espaces et ses apostrophes, et échappée pour XML puis pour aapt2. Chaque `{variable}` devient un
argument de `getString` (`%1$s`), dans l'ordre de sa première apparition. Un `%` est doublé quand
le texte a des variables ; sinon la ressource porte `formatted="false"`. Le générateur refuse ce
que le contrat refuse, en nommant la clé : une clé hors format, deux clés qui font la même
ressource, une accolade hors variable, un caractère de contrôle ou un séparateur de ligne. Ses
tests relisent `strings/fr.json` et décodent le XML produit comme aapt2.

**Les couleurs de `design/dist`, compilées telles quelles.** `SchussTokens.kt` est une source de
l'app, ajoutée par l'API des variantes d'AGP et exclue de ktlint. `palette()` donne la palette
de l'apparence choisie par `core`.

**Le cœur Rust par UniFFI et JNA.** L'app prend l'AAR de JNA, avec sa bibliothèque pour chaque
ABI. cargo-ndk construit `libschuss_ffi.so` à chaque build, pour l'API 26, en `--release
--locked`. Le chemin du registre de Cargo, que gardent les messages de panique, est réécrit en
`/cargo` : les mêmes sources donnent les mêmes octets, quels que soient la machine, le dossier
du dépôt et le home de Cargo. Le test JVM de `bindings` appelle le cœur de l'hôte
(`target/debug`) par les mêmes liaisons : toute la chaîne est testée sans émulateur. Les runners
de GitHub nomment d'autres NDK dans leur environnement (`ANDROID_NDK_ROOT` en 27.3) : la tâche
Gradle donne le NDK du catalogue à chaque variable que lit cargo-ndk, et les workflows et l'image
fixent `ANDROID_NDK_HOME` et `ANDROID_NDK_ROOT` au NDK qu'ils installent (`ci_pins`).

**Rien ne quitte le téléphone.** `allowBackup="false"` jusqu'à Android 11, et des règles
d'extraction qui excluent tout, de la sauvegarde dans le cloud comme du transfert vers un nouveau
téléphone, à partir d'Android 12, le stockage protégé par l'appareil (`device_root`,
`device_file`, `device_database`, `device_sharedpref`) compris. Les traces viendront ; la règle
est posée dès maintenant, et testée : un test JVM lit le manifeste fusionné et les règles,
domaine par domaine, et un test instrumenté vérifie que le système n'a pas le drapeau
`FLAG_ALLOW_BACKUP`.

**La fenêtre a déjà les couleurs de Givre.** Avant la première image de Compose, et sous
l'écran de démarrage à partir d'Android 12, le système peint la fenêtre. Son fond est
`window_background`, que `strings` écrit à chaque build depuis `design/dist/SchussTokens.kt` (le
`bg` de Givre, clair et sombre), jamais le fond Material du système.

**Les étapes, dans `verify` et `android.yml`.**
- `android` : la tâche `verify` de Gradle, c'est-à-dire :
  - ktlint 1.8.0, en style `ktlint_official` ;
  - Android Lint, avec les avertissements en erreurs. Trois contrôles sont coupés, car ils
    demandent au réseau la dernière version d'une dépendance : une version change par décision,
    et OSV-Scanner lit les alertes ;
  - les tests JVM de `core`, `strings` et `bindings` (JUnit Jupiter, kotest-property) ;
  - les tests JVM de l'app (JUnit 4), dont les captures de Paparazzi des quatre palettes ;
  - le build debug, avec son `.so`, et `checkDebugApk` : l'APK a `libschuss_ffi.so` et
    `libjnidispatch.so` pour arm64-v8a et x86_64, non compressées, et `zipalign -c -P 16` le
    trouve aligné sur des pages de 16 Ko ;
  - les tests instrumentés compilés (`assembleDebugAndroidTest`), sans émulateur ;
  - `checkPatchedVersions`.
- `android-audit` : OSV-Scanner sur les lockfiles de Gradle.
- `android-mutation` (`--mutants`, et sur une PR) : `cargo xtask pitest`, Pitest sur les lignes
  changées de `core` et `strings` depuis la base du diff, à tuer ou justifier. Ses mutateurs sont
  `STRONGER` (les défauts, plus le retrait de chaque condition et la mutation d'un `when`),
  `REMOVE_SWITCH` (le retrait de chaque cas d'un `when` sur une valeur, tour à tour) et
  `NON_VOID_METHOD_CALLS` (le retrait d'un appel dont le résultat sert) : avec les seuls défauts,
  l'échappement des textes (un `when` sur le caractère) n'avait qu'un mutant, sur le `%`. Pitest
  n'a pas de mutateur pour une chaîne écrite : un cas du `when` se teste par son retrait, et ses
  mutants portent le numéro de la ligne du `when`. Kotlin écrit une fonction `inline` de la
  bibliothèque standard (`require`, `firstOrNull`…) à des numéros de ligne après la fin du
  fichier : un mutant d'un fichier changé à une telle ligne est jugé comme s'il était sur une
  ligne changée. La logique de ces modules s'écrit quand même avec des `if` et des boucles, dont
  les mutants se relient à leur ligne. Un fichier changé sans aucun mutant échoue, et un mutant
  se justifie à côté de sa ligne ([vérification](../verification.md#mutants-justifiés)) : le
  build ne peut rien exclure. Les
  assertions de nullité que Kotlin ajoute pour les appelants Java sont coupées
  (`-Xno-param-assertions` et ses deux voisines) : elles ne feraient que des mutants qu'aucun
  test Kotlin ne voit.

**L'émulateur, dans la CI seulement.** L'espace Coder n'a pas KVM. `android-emulator.yml` lance
les tests instrumentés sur l'API 26 et l'API 37.0, en clair puis en sombre : la coquille, ses
textes, sa couleur de fond et l'Accessibility Test Framework. Tout le reste tourne aussi dans
Coder, par `cargo xtask verify`. `verify` ne rejoue pas ce workflow, mais ses tests de dérive le
lisent comme les autres : ni `continue-on-error`, ni d'autre condition que les leurs et celle qui
crée l'AVD, ni opérateur du shell dans une ligne de `run`, des blocs d'installation au texte
exact, et le script de l'émulateur tel quel, sans `|| true` qui cacherait l'échec d'un test.

## Les versions

| Outil | Version |
|---|---|
| Gradle (wrapper) | 9.9.4 |
| JDK (Temurin) | 21.0.13.1+2 |
| Android Gradle Plugin | 9.5.3 (Kotlin intégré) |
| Kotlin, plugin Compose | 2.5.0 |
| Compose BOM | 2026.12.00 (Compose 1.13.1) |
| `activity-compose` | 1.13.0 |
| SDK : plateforme, build-tools, NDK | 37.2, 36.0.0, 28.2.13676358 |
| cmdline-tools | 22.0 (la dernière dont `sdkmanager` ne télécharge rien dans le home) |
| cargo-ndk | 4.1.2 |
| JNA | 5.19.1 |
| MapLibre Native Android (`android-sdk-opengl`) | 13.8.1 |
| kotlinx-serialization-json | 1.13.0 |
| ktlint-gradle, ktlint | 15.0.1, 1.8.0 |
| Paparazzi | 2.0.0-alpha05.1 (la seule version qui prend en charge AGP 9) |
| gradle-pitest-plugin, Pitest, pitest-junit5-plugin | 1.19.0, 1.31.0, 1.2.3 |
| JUnit Jupiter (BOM), JUnit 4 | 6.1.3, 4.13.2 |
| kotest-property | 6.2.7 |
| AndroidX Test : runner, ext-junit | 1.7.0, 1.3.0 |
| OSV-Scanner | 2.7.1 |

## Pas encore

- le suivi (service de premier plan, baromètre) et Health Connect : avec leurs fonctionnalités ;
- les réglages et le stockage de la préférence d'apparence : vague 2 ;
- l'icône, que le couloir design a livrée (`design/dist/icons/android/`), et les polices, dont
  Schuss Mono reste à construire (#46) ;
- le build release signé et l'APK des releases GitHub.
