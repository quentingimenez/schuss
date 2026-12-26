# 0014 : l'ouverture du couloir ios

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

Le couloir ios fait l'app iPhone en SwiftUI, installée par SideStore
([cadrage](../cadrage.md)). Sa PR d'ouverture ([décision 0006](0006-ouverture-des-couloirs.md),
en parallèle du web et d'android d'après la [décision 0012](0012-ouverture-parallele-des-apps.md))
pose le squelette, son premier vrai test et toutes ses étapes du jalon 0. Ni le PC ni Coder ne
compilent iOS : seule la CI macOS de GitHub le fait.

## Choix

**SchussKit tourne sous Linux.** Le package `ios/SchussKit` n'importe ni UIKit ni SwiftUI et n'a
aucune dépendance : `swift test` le lance dans Coder et dans le job Linux de `ios.yml`, avec le
même Swift, 6.4.4 (l'archive de swift.org pour Debian 12 dans l'image, pour Ubuntu 24.04 en CI,
chacune vérifiée par son SHA-256 ; leurs signatures GPG ont été vérifiées une fois, avec la clé
« Swift 6.x Release Signing Key »). `verify` rejoue trois étapes : `ios-format`
(`swift format lint --strict`, le swift-format livré avec Swift), `ios-kit` (`swift test`, les
avertissements en erreurs) et `ios-shellcheck` (shellcheck sur les scripts de `ios/scripts/`, que
seuls les jobs macOS lancent). Dans l'image, seul `swift` est sur le `PATH`, lié dans
`/usr/local/bin` : le clang, le lld et les outils LLVM de la chaîne n'y sont pas, comme sur
l'Ubuntu de la CI. Le premier vrai code : le choix de l'apparence (Givre par défaut,
dans le schéma du système, sauf choix enregistré), testé sur toutes les valeurs enregistrées
voisines des bonnes.

**Les textes sont générés, jamais écrits.** L'outil `schuss-texts` (SchussKit) écrit
`strings/fr.json` en Swift, une constante par texte et une fonction par texte à variables. Il
refuse une clé hors du format du contrat, deux clés qui donnent le même nom Swift, une accolade
hors d'une variable, et échappe tout caractère invisible ou de contrôle. Ses tests tournent sous
Linux, dont une propriété d'aller-retour lue par un décodeur des littéraux Swift écrit à part.

**Le projet Xcode vient de XcodeGen 2.49.1, généré en CI et jamais committé.** Sa spec,
`ios/project.yml`, est courte et se relit ; le projet généré, non. XcodeGen s'installe par son
archive publiée, vérifiée par SHA-256, sans compte ni gestionnaire d'outils. Tuist demande mise
et un projet en Swift, plus lourd pour un seul écran. Le format JSON de projet d'Xcode 27.2
(`.xcproj`) se relit aussi, mais il est neuf et n'existe qu'avec Xcode 27.2 : à revoir s'il
se stabilise. `ios/Package.resolved` est committé et copié dans le projet ; xcodebuild
n'accepte que ces versions (`-onlyUsePackageVersionsFromResolvedFile`).

**L'app compile les contrats là où ils sont.** `design/dist/SchussTokens.swift`,
`ffi/bindings/swift/schuss.swift` et le `Texts.swift` généré sont des sources de la cible, jamais
des copies. La bibliothèque statique du crate ffi vient de l'XCFramework assemblé en CI par
`xcodebuild -create-xcframework`, depuis les deux bibliothèques que construisent les étapes `ios`
et `ios-sim` (la même ligne que `ffi.yml`), avec l'en-tête et le modulemap des liaisons.
L'app suit le schéma du système, sauf choix enregistré (`schuss.theme`, `schuss.scheme` dans
UserDefaults), et appelle `coreVersion()`.

**La CI macOS** (`ios.yml`, jobs `ios app` et `ios mutation`) tourne sur l'image `xcode-27`, avec
Xcode 27.2 choisi par `xcode-select` et le simulateur iPhone 17 sous iOS 27.2. Elle fait ce que
Linux ne peut pas : l'XCFramework, le projet, les tests unitaires, les captures en clair et en
sombre (swift-snapshot-testing 1.19.7, quatre palettes), les tests d'interface avec l'audit
d'accessibilité d'XCTest, l'`.ipa` non signé, et sur une PR, Muter. Le job
`ios app` a 30 minutes au plus, `ios mutation` en a 25. Avant ses tests, `ios app` attend que le
simulateur soit prêt (`simulator.sh`, voir [`ios/CLAUDE.md`](../../ios/CLAUDE.md)). Les captures,
les bundles de résultats d'un échec et l'`.ipa` partent en artefacts.

**Les filtres de chemins** : `ios/`, `ffi/`, `core/`, `contracts/`, `design/dist/`, `strings/`
et le workflow, comme prévu, plus `fixtures/` (un changement de fixture relance tous les
couloirs, [agents](../agents.md)), `Cargo.toml` (la version que donne `coreVersion()`),
`Cargo.lock` et `rust-toolchain.toml` (ce que compile le crate ffi), et `style/dist/` (le style
généré de la carte, que l'app embarque et que lisent les tests de SchussKit). Sur `main`,
tout tourne.

**Muter ne tourne que sur la CI macOS.** Il n'a ni binaire ni essai de bout en bout sous Linux,
et nous n'avons pas trouvé d'autre outil de mutation de Swift qui en ait. Muter 17 mute, sur une
PR, chaque fichier des sources de SchussKit changé depuis la base : c'est plus strict que les
lignes changées, que Muter ne sait pas viser. `ios/scripts/mutate.sh` échoue dès qu'un mutant
n'est pas tué (survivant, sans couverture ou erreur de compilation), ou que Muter ne rapporte pas
exactement les fichiers qu'il a reçus : `ios/scripts/muter-verdict.sh` en juge, testé par
`ci_pins` sur des rapports fabriqués. L'outil `schuss-texts` en est exclu : son test est la
construction de l'app, qui le lance sur `strings/fr.json`, puis les tests d'interface, qui lisent
ce qu'il a écrit. Le job de mutation est donc la porte de mutation d'iOS, hors de
`verify --mutants`.

**Le test anti-divergence garde une liste fermée.** Les lignes que seul macOS lance sont six
scripts de `ios/scripts/`, écrits à l'identique dans `MACOS_ONLY` (`xtask/src/verify.rs`). Elles
ne passent que dans un job macOS (`runs-on` en `macos-` ou `xcode-`) de `ios.yml`, et ses tests
refusent toute autre ligne, la même ligne ailleurs, ou un script de plus. Un envoi d'artefact
(`actions/upload-artifact`) peut tourner sans condition, après un échec ou toujours : il ne lance
rien et ne change aucun verdict ; ses chemins sont une liste fermée. La règle du web
([décision 0011](0011-couloir-web.md)) n'admettait qu'un envoi après un échec : elle s'élargit,
car iOS garde aussi les captures et l'`.ipa` d'un run vert. `ci_pins` vérifie que
Xcode, le simulateur, XcodeGen et Muter ne sont épinglés qu'une fois, dans l'`env` de `ios.yml`,
que les scripts les lisent sans en écrire la valeur, et que les jobs macOS tournent sur l'image
de leur Xcode. Il épingle aussi ce que font ces scripts : `test.sh` construit le schéma
`Schuss`, dont le test a `SchussTests` et `SchussUITests`, puis lance ces deux cibles, sans test
écarté ; `ipa.sh` construit sans
signer, et rien ne donne au projet d'équipe, de profil ni de droit. Le nom de l'app sur l'écran
d'accueil et sa version, dans `project.yml`, sont `app.name` de `strings/fr.json` et la version
du cœur (`[workspace.package]` de `Cargo.toml`). actionlint 1.7.12 ne connaît pas l'étiquette `xcode-27` :
`.github/actionlint.yaml` la déclare, et elle seule.

## Ce qui tourne où

| Contrôle | Coder (`verify`) | CI Linux | CI macOS |
|---|---|---|---|
| Format du Swift de `ios/` | `ios-format` | `ios kit` | |
| Tests de SchussKit | `ios-kit` | `ios kit` | |
| shellcheck des scripts de `ios/scripts/` | `ios-shellcheck` | `ios kit` | |
| Options des scripts macOS, nom et version de l'app, verdict de Muter | `tests` (`ci_pins`) | `rust` | |
| Bibliothèques statiques du crate ffi | `ios`, `ios-sim` | `ffi ios` | `ios app` |
| Build de l'app, tests unitaires, captures, tests d'interface et audit | | | `ios app` |
| `.ipa` non signé | | | `ios app` |
| Muter sur SchussKit | | | `ios mutation` (PR) |

## Les contraintes de SideStore

- L'`.ipa` n'est pas signé (`CODE_SIGNING_ALLOWED=NO`) et contient `Payload/Schuss.app` :
  SideStore le signe avec l'identifiant Apple de l'utilisateur. Le dépôt n'a ni certificat, ni
  profil, ni équipe.
- Un seul identifiant d'app (`io.github.quentingimenez.schuss`), sans extension ni droit
  (entitlement) : chacun coûterait un des 10 identifiants de la semaine.
- iOS 17 au minimum, iPhone seul, en portrait.

## Les versions

| Outil | Version | Où |
|---|---|---|
| Swift pour Linux | 6.4.4 | image Coder, job `ios kit` |
| Xcode | 27.2 (Swift 6.4), image `xcode-27` | jobs macOS |
| Simulateur | iPhone 17, iOS 27.2 | job `ios app` |
| XcodeGen | 2.49.1 | job `ios app` |
| swift-snapshot-testing | 1.19.7 | `ios/project.yml` |
| MapLibre Native | 7.1.0 | `ios/project.yml` |
| Muter | 17 | job `ios mutation` |
| actions/upload-artifact | 7.0.2 | `ios.yml` |
| Mode du langage | Swift 6 | SchussKit et l'app |

`ios/scripts/xcode.sh` vérifie que le Swift d'Xcode a la version majeure et mineure de celui de
Linux.

## Ce qui reste aux vagues 1 et 2

- les bibliothèques du crate ffi en release pour l'`.ipa` (la CI lie celles de debug) ;
- les polices de l'identité (Archivo, Schuss Mono) dans l'app : le shell prend celles du système ;
- l'écran des licences (UniFFI, MPL-2.0, [décision 0009](0009-couloir-ffi.md)) ;
- le choix du thème dans l'app, le suivi (sans HealthKit :
  [décision 0021](0021-healthkit-hors-du-jalon-0.md)) ;
- l'`.ipa` publié dans les releases et la source SideStore ([architecture](../architecture.md)) ;
- les essais sur l'iPhone de l'utilisateur, critère de sortie du jalon 0.
