# Couloir ios

Ces consignes complètent le [`CLAUDE.md`](../CLAUDE.md) de la racine. Le couloir ios possède
`ios/`, et rien d'autre. Ses choix et leurs raisons sont dans la
[décision 0014](../docs/decisions/0014-couloir-ios.md).

## Ce que c'est

- `SchussKit/` : un package Swift sans UIKit ni SwiftUI, sans dépendance. Toute la logique de
  l'app y vit, testée sous Linux (Coder et le job `ios kit`). Sous macOS, seule la passe de
  référence de Muter lance ses tests, sur une PR qui change ses sources :
  - `SchussKit` : l'apparence (thème Givre ou Poudreuse, clair ou sombre), d'après les choix
    enregistrés et le schéma du système ;
  - `SchussTexts` et l'outil `schuss-texts` : `strings/fr.json` en Swift (`enum Texts`).
- `Schuss/` : l'app SwiftUI, des vues sans logique. `SchussTests/` : ses tests unitaires et
  ses captures (swift-snapshot-testing), `SchussUITests/` : ses tests d'interface (XCUITest).
- `project.yml` : le projet Xcode, que XcodeGen génère en CI. Le projet généré n'est jamais
  committé ; `Package.resolved` l'est.
- `scripts/` : ce que les jobs macOS de `ios.yml` lancent, et rien d'autre.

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
  ouvert, sinon `map.attribution`. Elle est toujours visible, sans geste, et ouvre la page de
  copyright d'OpenStreetMap. Le bouton d'attribution et le logo de MapLibre restent cachés
  ([décision 0020](../docs/decisions/0020-credit-de-la-carte.md)).
- Le couloir lit sans y toucher : les contrats, `docs/specs/`, `strings/`, `design/dist/`,
  `style/` et `ffi/bindings/swift/`.
- Il te manque une étape de CI, un outil ou un changement de contrat : arrête-toi et
  demande-le. L'orchestrateur l'ajoute sur `main`, puis tu rebases.

## Commandes

Dans Coder, depuis le worktree de la tâche, avec ta propre copie :
- pendant le travail : `projet run --copy <id> 'swift test --package-path ios/SchussKit'` ;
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
  `-n xcresult` pour le détail d'un échec de test.

Le job `ios app` construit l'XCFramework, génère les textes et le projet, lance les tests sur le
simulateur, puis construit l'`.ipa`. Le job `ios mutation` lance Muter sur une PR.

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
