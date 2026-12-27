# Couloir ios

Ces consignes complètent le [`CLAUDE.md`](../CLAUDE.md) de la racine. Le couloir ios possède
`ios/`, et rien d'autre. Ses choix et leurs raisons sont dans la
[décision 0014](../docs/decisions/0014-couloir-ios.md).

## Ce que c'est

- `SchussKit/` : un package Swift sans UIKit ni SwiftUI, sans dépendance. Toute la logique de
  l'app y vit, testée sous Linux (Coder et le job `ios kit`). Sous macOS, seule la passe de
  référence de Muter lance ses tests, sur une PR qui change ses sources :
  - `SchussKit` : ce que l'app décide ([le détail](#ce-que-schusskit-décide)) : l'apparence, le
    style et l'état de la carte, l'enregistrement des positions et le baromètre ;
  - `SchussTexts` et l'outil `schuss-texts` : `strings/fr.json` en Swift (`enum Texts`).
- `Schuss/` : l'app SwiftUI, des vues sans logique : la coquille (`RootView`, `ShellView`) et
  [la carte de MapLibre](#la-carte-dans-lapp) (`StyledMap.swift`). `SchussTests/` : ses tests
  unitaires et ses captures (swift-snapshot-testing), `SchussUITests/` : ses tests d'interface
  (XCUITest).
- `project.yml` : le projet Xcode, que XcodeGen génère en CI. Le projet généré n'est jamais
  committé ; `Package.resolved` l'est.
- `scripts/` : ce que les jobs macOS de `ios.yml` lancent, et rien d'autre.

## Ce que SchussKit décide

- **L'apparence** (`Appearance`) : thème Givre ou Poudreuse, clair ou sombre, d'après les choix
  enregistrés et le schéma du système.
- **La carte** :
  - `MapStyle` : le nom du fichier de `style/dist/` pour une apparence, et son JSON avec
    l'adresse des glyphes de l'app. Ses clés sont écrites en ordre : le même style donne les
    mêmes octets à chaque fois ;
  - `MapStep` : ce que la vue fait du style qu'on lui donne, après celui qu'elle a reçu en
    dernier. Pas de style : la carte échoue. Le même : elle le garde, et MapLibre ne le
    recharge pas. Un autre : elle le dessine ;
  - `MapState` : la carte charge, est prête, ou a échoué pour de bon. Il donne le texte à
    montrer (`map.loading`, `map.failed`) et dit si la coquille montre la carte et son crédit ;
  - `MapCredit` : la page que le crédit ouvre.
- **L'enregistrement** ([spec](../docs/specs/enregistrement.md)) :
  - `TrackPoint` : un point, sa conversion depuis les valeurs brutes d'un `CLLocation`, et la
    distance entre deux positions ;
  - `TrackFilter` : garde ou rejette chaque point par les six règles, dans leur ordre ;
  - `TrackFiles` : le nom des fichiers (`<début>-<numéro>.track`, en UTC), la ligne d'un point,
    et la relecture d'un fichier, qui ignore une ligne abîmée ;
  - `TrackSummary` : les points gardés, les minutes, le plus long trou et les points rejetés ;
  - `TrackRecorder` : filtre chaque point, écrit les points gardés (600 par fichier au plus),
    tient le résumé, s'arrête à la première écriture ratée, et relit le dernier
    enregistrement d'un dossier ;
  - `RecordingSession` : les enregistrements d'un lancement de l'app. Elle reçoit l'appui sur le
    bouton, l'accès à la position et les positions converties, et rend ce que l'app doit faire
    (`LocationCommand` : demander, démarrer, arrêter). L'écran lit son `state`, une copie. Elle
    n'est pas `Sendable` : un seul acteur de l'app la tient ;
  - `Barometer` : la dernière mesure valide (de 300 à 1 100 hPa) et l'état à montrer : absent,
    refusé, en attente ou mesuré. L'app lui donne l'accès au capteur, `MotionAccess`, un cas par
    statut de `CMAltimeter`.

Ces types prennent des valeurs simples (des nombres, un dossier) : SchussKit n'importe que
Foundation. **Rien dans l'app n'appelle encore l'enregistrement ni le baromètre** : `Schuss/`
n'importe ni CoreLocation ni CoreMotion, et ne demande aucune permission (#33, #138).

## La carte dans l'app

- **MapLibre Native 7.1.0**, le paquet binaire `maplibre-gl-native-distribution`, en version
  exacte dans `project.yml`. Seule la cible de l'app le déclare.
- **Les styles viennent de `style/dist/`**, pris là où ils sont : le dossier entre dans le
  bundle de l'app sous le nom `dist`, jamais copié dans `ios/` (un test de SchussKit le tient).
  `MapStyle.bundled(for:)` (`MapContract.swift`) lit celui de l'apparence et lui donne les
  glyphes de l'app, `asset://dist/glyphs/…` : aucune adresse du réseau.
- **`MapLibreMap`** (`StyledMap.swift`) tient la carte de MapLibre et ne décide rien : il
  demande son pas à `MapStep` et le suit. Il crée sa carte avec un style vide : sans style,
  MapLibre demande le sien au réseau. Il cache le logo, le bouton d'attribution et la boussole
  de MapLibre, et se présente comme un seul élément d'accessibilité, nommé par `map.title`.
- **Il dit à la coquille ce qui arrive** : MapLibre a dessiné le style, ou la carte a échoué.
  `RootView` garde le `MapState`. `ShellView` montre la carte sur tout l'écran avec son crédit
  (`MapCreditLink`) ; une fois la carte en échec, il montre le texte à sa place, sans crédit.
- Aujourd'hui l'app n'ouvre aucun paquet : le crédit est toujours `map.attribution`. Les
  sources des styles sont vides : la carte ne montre que le fond de son style.

## Les règles du couloir

- **Les textes viennent de `strings/fr.json`**, par `Texts` (généré). Aucun texte de l'app
  écrit en dur, même pour un essai. Un texte qui manque se demande à l'orchestrateur.
- **Les couleurs viennent des jetons**, `SchussTokens` de `design/dist/`, compilé là où il est,
  jamais recopié. Aucune couleur écrite en dur, ni couleur du système.
- **La logique va dans SchussKit**, avec ses tests. Une vue lit des valeurs et les affiche ;
  un `if`, un calcul ou un choix dans une vue est un défaut.
- **Pas de réseau dans les tests**, ni de fichier hors du dépôt. Les tests de SchussKit lisent
  au plus les contrats, par le chemin de leur source. Une exception : les tests de
  l'enregistrement ([spec](../docs/specs/enregistrement.md)) écrivent dans un dossier
  temporaire du système, que chaque test crée puis supprime.
- **Les liaisons de ffi** (`ffi/bindings/swift/`) se compilent telles quelles dans l'app ; la
  bibliothèque statique vient de l'XCFramework que la CI assemble.
- **Pas de signature** : ni certificat, ni profil, ni équipe. L'`.ipa` n'est pas signé ;
  SideStore le signe sur le téléphone. Pas d'extension ni de droit (entitlement) sans décision :
  chacun coûte un identifiant d'app à SideStore.
- **Une seule ligne de crédit sur la carte**, dessinée par l'app : l'`attribution` du paquet
  ouvert, sinon `map.attribution`. Elle est visible sans geste tant que la carte l'est, pendant
  le chargement aussi, et ouvre la page de copyright d'OpenStreetMap. Une fois la carte en
  échec, la coquille ne montre ni carte ni crédit. Le logo et le bouton d'attribution de
  MapLibre restent cachés ([décision 0020](../docs/decisions/0020-credit-de-la-carte.md)) ; sa
  boussole l'est aussi.
- Le couloir lit sans y toucher : les contrats, `docs/specs/`, `strings/`, `design/dist/`,
  `style/`, `ffi/bindings/swift/`, le Rust de `ffi/` et de `core/` que la CI compile, et la
  version du cœur dans le `Cargo.toml` de la racine.
- Il te manque une étape de CI, un outil ou un changement de contrat : arrête-toi et
  demande-le. L'orchestrateur l'ajoute sur `main`, puis tu rebases.

## Commandes

Dans Coder, depuis le worktree de la tâche, avec ta propre copie :
- pendant le travail, avec le fuseau de la CI, sans lequel le test du fuseau échoue :
  `projet run --copy <id> 'TZ=Pacific/Kiritimati swift test --package-path ios/SchussKit'` ;
- le format : `projet run --copy <id> 'swift format lint --strict --recursive ios'` ; pour le
  corriger, `swift format format --in-place --recursive ios` dans Coder, puis
  `git diff` rapporté et appliqué sur le PC ;
- avant la PR : `projet run --copy <id> 'cargo xtask verify'`, puis
  `projet run --copy <id> 'git add -N . && cargo xtask verify --mutants'`.

`verify` rejoue le job Linux de `.github/workflows/ios.yml` : `ios-format`, `ios-kit` et
`ios-shellcheck`. Un script ajouté à `scripts/` s'ajoute aussi à l'étape `ios-shellcheck` et à la
ligne de `ios.yml` : un test le vérifie. Ni le PC ni Coder ne compilent l'app : le reste ne
tourne que sur la CI macOS.

## La CI macOS

Pousse la branche et ouvre une PR en brouillon : `ios.yml` tourne sur chaque push. Lis-la avec
`gh` :
- `gh run list --branch <branche> --workflow ios.yml` ;
- `gh run view <id> --log-failed` pour l'échec ;
- `gh run download <id> -n screenshots` pour les captures, `-n Schuss-ipa` pour l'`.ipa`,
  `-n xcresult` pour le détail d'un échec de test, un paquet par cible.

Le job `ios app` construit l'XCFramework, génère les textes et le projet, lance les tests sur le
simulateur, puis construit l'`.ipa`. Avant les tests, `scripts/simulator.sh` démarre le
simulateur, y coupe trois services (les fonds d'écran, les notifications d'Apple et les journaux)
et attend que Réglages s'ouvre et se ferme trois fois de suite en 5 s au plus. En effet, ces
services figent la machine de la CI, et XCTest n'accorde que 60 s à chaque étape d'un lancement.
Au bout de 8 minutes, il n'essaie plus et les tests partent quand même. Un test qui a besoin d'un
de ces services ne peut donc pas passer sur la CI, et l'`xcresult` d'un échec peut avoir moins de
journaux du simulateur. Le job `ios mutation` lance Muter sur une PR.

## Ce que chaque endroit prouve

- **Coder et `ios kit`** (Linux) : `swift test` lance tous les tests de SchussKit, avec les
  avertissements en erreurs. La logique se prouve là : l'apparence, le style, le pas et l'état
  de la carte, l'enregistrement dans un dossier temporaire, le baromètre, la génération des
  textes. Rien de l'app n'y compile : ni les vues, ni MapLibre.
- **`ios app`** (macOS, le simulateur `iPhone 17` sous iOS 27.2) : l'app compile avec
  l'XCFramework du cœur, `SchussTests` et `SchussUITests` tournent, puis l'`.ipa` non signé se
  construit. Ce job ne lance pas les tests de SchussKit : le schéma `Schuss` n'a que ces deux
  cibles de test. Pour la carte, il tient :
  - dans les objets de MapLibre (`MapLibreTests`) : le style dessiné puis le suivant, un style
    déjà dessiné que rien ne recharge, l'échec sans style ou avec un style refusé, les
    ornements cachés, la carte créée sans le style par défaut de MapLibre, et aucune demande
    au réseau pendant que la carte dessine les quatre styles ;
  - à l'écran (`ShellUITests`) : la carte sur tout l'écran, dans la couleur de fond de son
    style, un seul crédit, un lien qu'un toucher atteint, aucun libellé hors de
    `strings/fr.json`, et l'audit d'accessibilité ;
  - par les captures (`ShellSnapshotTests`, `MapCreditTests`) : la coquille dans chaque état de
    la carte et chaque palette, et le crédit sur plusieurs lignes au plus grand texte. Une
    couleur y tient la place de la carte, qu'un test de capture ne dessine pas.
- **`ios mutation`** (macOS, sur une PR) : Muter mute en entier chaque fichier changé des
  sources de SchussKit, sauf `schuss-texts`. C'est le seul moment où les tests de SchussKit
  tournent sous macOS. Sans fichier changé, il ne lance rien. Il ne mute pas l'app.

Les limites, à redire dans chaque rapport :
- l'app n'a tourné que sur le simulateur de la CI, **jamais sur un iPhone** ;
- le simulateur de la CI reste en clair quand le test d'interface demande le sombre à
  l'appareil. L'app lancée n'y est vue en sombre que par le schéma enregistré. Qu'elle suive
  le sombre du système ne se lit que dans les tests unitaires, sur une fenêtre ou un
  environnement forcés en sombre (#137) ;
- la carte est un seul élément de l'écran : le test d'interface n'y lit aucun libellé. Il lit
  la capture là où un logo serait dessiné ; seul `MapLibreTests` tient le bouton d'attribution
  et la boussole cachés, dans les objets de MapLibre ;
- les capteurs (`CLLocation`, `CMAltimeter`), les permissions, l'arrière-plan et la protection
  des fichiers n'ont aucun test sur le simulateur : l'app ne les branche pas encore.

## Tests

- SchussKit : Swift Testing, dans `SchussKit/Tests/`. Les propriétés tournent sur un
  générateur à graine (SplitMix64) : un échec se rejoue à l'identique.
- L'app : XCTest dans `SchussTests/` et `SchussUITests/`. Une capture nouvelle échoue au
  premier passage et s'enregistre : télécharge-la, regarde-la, puis committe-la dans
  `SchussTests/__Snapshots__/`.
- Muter mute chaque fichier changé des sources de SchussKit, sur une PR (`scripts/mutate.sh`).
  Chaque mutant manqué est tué par un test, ou justifié à côté du code : un bloc
  `// muter:disable` … `// muter:enable`, précédé d'un commentaire qui donne la catégorie
  (équivalent…) et le risque résiduel. Jamais dans `docs/verification.md`, qui est à
  l'orchestrateur.
