# Consignes pour les agents : Schuss

Schuss est une app de ski pour toute la France. Elle montre la carte des domaines (pistes par
difficulté, remontées, lieux), calcule des itinéraires dans le domaine et suit la journée.
Elle existe en trois versions : iPhone (SwiftUI, installée par SideStore), Android
(Kotlin/Compose) et web.

Ces consignes s'appliquent à tout agent qui travaille ici : orchestrateur, sous-agent, worktree.
Elles valent aussi pour le collaborateur humain WardenPro. Une instruction explicite de
l'utilisateur dans la demande en cours l'emporte.

## État du projet

**Jalon 0, vague 1 en cours.** En place : `ci-gate`, commitlint, `cargo xtask verify` (Rust,
scripts du dépôt, workflows, audit npm, design, web, SchussKit, android, `--mutants`), la CI
Rust, l'étape du fuzz et la nuit (`fuzz-check` ; `nightly.yml` : le fuzz et la mutation
complète de `design/`), le devcontainer, et les
contrats ([`contracts/README.md`](contracts/README.md)) : le format 1 du paquet et son corpus,
l'API 1 du cœur, les textes, les specs de la connexité et de l'enregistrement, et la station de
référence
([`fixtures/pralouvet-1850`](fixtures/pralouvet-1850/README.md)). Tous les couloirs sont
ouverts : core ([`core/CLAUDE.md`](core/CLAUDE.md)), pipeline
([`pipeline/CLAUDE.md`](pipeline/CLAUDE.md)), ffi ([`ffi/CLAUDE.md`](ffi/CLAUDE.md), avec
`ffi.yml`), design ([`design/CLAUDE.md`](design/CLAUDE.md), avec `design.yml` : jetons,
`design/dist/` et test de contraste, et `style.yml` : le style de la carte), web
([`web/CLAUDE.md`](web/CLAUDE.md), avec `web.yml`), ios ([`ios/CLAUDE.md`](ios/CLAUDE.md), avec
`ios.yml` : SchussKit sous Linux, l'app et Muter sur macOS) et android
([`android/CLAUDE.md`](android/CLAUDE.md), avec `android.yml` et `android-emulator.yml`).

Vague 1, mergé :
- le cœur lit un paquet et mesure la connexité (#25, #26) ;
- la ffi l'expose à Swift, à Kotlin et au web (#27) ;
- le pipeline transforme un domaine d'OpenSkiMap en paquet (#28). Sur Val Cenis, la station
  test, le cœur relie 124 pistes sur 152 et 27 remontées sur 32, en 5 îlots ;
- l'identité est déclinée : typographie, logo, icônes, couleurs des niveaux et pictogrammes
  (#29) ;
- le style de la carte existe dans les quatre palettes (#30) ;
- la coquille web montre la carte (#31) ;
- les deux apps ont la logique de l'enregistrement d'une trace, sans l'app autour : convertir une
  position, la filtrer, l'écrire dans les fichiers d'un enregistrement, les relire, les résumer,
  et dire l'état du baromètre. Une session (`RecordingSession`) démarre et arrête
  l'enregistreur, et donne à l'écran une copie de son état. Tout est dans `ios/SchussKit` (#90,
  #91, #93, #94, #96, #97, #117, #149) et dans `android/core` (#92, #95, #98, #101, #104, #120,
  #150, #151), testé sous Linux et sur la JVM, jamais sur un téléphone ;
- l'app iPhone dessine la carte de MapLibre dans sa coquille, dans le style de la palette ; un
  test tient que MapLibre ne demande rien au réseau en dessinant les quatre styles (#68, #82,
  #85, #105, #106, #107). Vu sur le simulateur de la CI seulement ;
- l'app Android dessine la carte de MapLibre dans sa coquille, sans accès au réseau, avec les
  états de la carte et son crédit ; il ne reste sur la carte que ce que l'app dessine (#71,
  #75, #76, #89). `android/core` choisit le style et l'état, et décide quand redemander une
  image à une carte restée couverte (#121) et quand libérer la mémoire de la carte (#135). Vu
  sur les émulateurs de la CI seulement ;
- une session cloud a son script d'installation, ses contrôles et son guide (#152, #153, #154),
  jamais essayés dans une vraie session cloud.

Reste à faire dans le jalon 0, par ses tickets :
- sur Android (#32) : brancher la session dans l'app, par le service de premier plan, avec les
  permissions, l'écran et le baromètre ;
- sur iOS (#33) : brancher la session dans l'app, les permissions, le suivi en arrière-plan,
  la protection des fichiers (#138), le baromètre, et les licences des bibliothèques (#103) ;
- les suites des relectures : #144 (iOS), #140 (Android), et la preuve du schéma de l'appareil
  dans la CI (#137). De #136 (iOS), il reste à voir le lancement de l'app tenir sur la CI, depuis
  #160 ;
- la CI : durcir les jobs android (#40), la porte qui peut passer avant un workflow en file
  (#122), les filtres de chemins liés aux builds (#115), l'audit des paquets Swift (#102), le
  rapport de Muter (#81), l'alerte de la nuit (#80) ;
- hors des apps : la mutation du design (#79), le diff de la mutation du web (#78), la note du
  crédit dans le style (#72) ;
- la vague 2, l'intégration ([feuille de route](docs/roadmap.md)).

Ne présente rien comme compilé, testé ou vérifié qu'une étape existante n'a pas lancé.

## Où trouver quoi

| Sujet | Document |
|---|---|
| Vision, contraintes et leurs sources, fonctionnalités | [docs/cadrage.md](docs/cadrage.md) |
| Architecture et raisons de chaque choix | [docs/architecture.md](docs/architecture.md) |
| Jalons et critères de sortie | [docs/roadmap.md](docs/roadmap.md) |
| Sources de données, licences, attribution | [docs/donnees.md](docs/donnees.md) |
| Identité visuelle | [docs/identite.md](docs/identite.md) |
| Organisation des agents, GitHub, CI | [docs/agents.md](docs/agents.md) |
| Travailler dans une session cloud, sans Coder | [docs/cloud.md](docs/cloud.md) |
| Rigueur de test (le pipeline de LiveChat) | [docs/verification.md](docs/verification.md) |
| Décisions prises depuis le cadrage | [docs/decisions/](docs/decisions/) |

## Langue

- Docs et textes de l'app en français. Les textes de l'app tutoient, avec des phrases courtes
  et directes.
- Code, commentaires, noms, messages de commit et titres de PR en anglais.

## Couloirs : un dossier, un seul propriétaire

Deux agents n'écrivent jamais dans les mêmes fichiers. Écris seulement dans les dossiers de ton
couloir. Tout le reste se lit sans y toucher, avec une seule exception : `Cargo.lock`, que cargo
change quand un couloir Rust ajoute une dépendance
([décision 0006](docs/decisions/0006-ouverture-des-couloirs.md)).

| Couloir | Dossiers qu'il possède | Ce qu'il lit sans y toucher |
|---|---|---|
| core | `core/` | `contracts/`, `fixtures/`, `docs/specs/`, `strings/` |
| ffi | `ffi/`, `wasm/` | `contracts/schuss.udl`, `fixtures/`, `core/` |
| pipeline | `pipeline/` | `contracts/bundle.schema.json`, `contracts/README.md`, `fixtures/`, `core/` |
| ios, android | `ios/`, `android/` | contrats, `docs/specs/`, `strings/`, `design/dist/`, `style/`, `ffi/`, `core/`, `Cargo.toml` (la version du cœur) |
| web | `web/` | contrats, `docs/specs/`, `strings/`, `design/dist/`, `style/` |
| design | `design/`, `style/` | `docs/identite.md`, `contracts/bundle.schema.json`, `contracts/README.md`, `fixtures/pralouvet-1850/` |
| backend (J5) | `backend/` | `contracts/api.openapi.yaml` |
| orchestrateur | `contracts/`, `fixtures/`, `strings/`, `docs/`, `.github/`, `xtask/`, `.devcontainer/`, `scripts/`, les fichiers de la racine, les `CLAUDE.md` | tout |

L'orchestrateur ouvre chaque couloir avant sa première tâche : son squelette, ses étapes de CI,
ses outils dans l'image Coder et son propre `CLAUDE.md` (`core/CLAUDE.md`…), qui complète
celui-ci. S'il te manque un outil, une étape ou une exception d'audit, arrête-toi et demande-le :
l'orchestrateur l'ajoute sur `main`, puis tu rebases.

## Les contrats

`contracts/`, `fixtures/`, `strings/fr.json`, `design/dist/`, `style/dist/` et `docs/specs/` sont
la seule source de vérité entre les couloirs. **Seul l'orchestrateur les modifie.** Il écrit une
note dans `docs/decisions/` et monte la version du contrat. Si tu as besoin d'un changement de
contrat, demande-le dans ton rapport de fin ; ne le fais pas toi-même. Une exception :
`design/dist/` et `style/dist/`, que le couloir design régénère depuis leurs sources dans sa
propre PR. Cette PR le signale comme un changement de contrat. Renommer ou retirer un jeton, une
source, un emplacement (`slot-*`) ou une image du style demande une note de décision, car les apps
les lisent (décisions [0010](docs/decisions/0010-couloir-design.md) et
[0016](docs/decisions/0016-style-de-carte.md)).
Les fixtures dorées (`fixtures/golden/`) sont intouchables.

## Le flux d'une tâche

Chaque tâche part d'un ticket GitHub (« fiche de tâche ») ; le détail est dans
[docs/agents.md](docs/agents.md).

1. Une branche courte depuis `origin/main` à jour : `<type>/<slug>` (`feat/`, `fix/`, `docs/`,
   `test/`, `chore/`…).
2. L'agent testeur écrit d'abord les tests rouges, à partir de la spec, sur cette branche.
3. L'agent d'implémentation reprend la même branche et fait passer les tests.
4. Vérification dans Coder, jamais sur le PC :
   `projet run --copy <id> 'cargo xtask verify'`, puis
   `projet run --copy <id> 'git add -N . && cargo xtask verify --mutants'`. Chaque agent a sa
   propre copie : Coder n'accepte qu'une commande à la fois par copie.
5. Sabotage de l'invariant du produit (jamais du harnais) : le test nommé doit échouer. Restaure
   ensuite le fichier octet pour octet. La preuve va dans le corps du commit.
6. Une PR vers `main` avec le rapport de fin (modèle de PR) et `Closes #<ticket>`.
7. Revue par un agent indépendant ; l'auteur corrige.
8. L'orchestrateur relance `verify` lui-même, relit le diff, puis merge par commit de merge une
   fois `ci-gate` vert.

**iOS** : ni le PC ni Coder ne compilent l'app iOS ; Coder teste seulement `ios/SchussKit`.
Pousse ta branche ; la CI macOS compile, teste, mute et produit l'`.ipa` et les captures. Lis ses
journaux avec `gh`.

## Ce que chaque test doit prouver

Le détail est dans [docs/verification.md](docs/verification.md).

- Un correctif s'accompagne d'un test qui reproduit le bug tel qu'il se produisait.
- Une fonctionnalité s'accompagne de trois tests au moins : le cas nominal, un cas limite, et le
  cas où elle ne doit rien changer.
- Le test fait partie du même diff et de la même PR.
- Interdits :
  - affaiblir, ignorer ou supprimer un test pour faire passer le code ;
  - des assertions recopiées de l'implémentation ;
  - un test qui ne peut pas échouer ;
  - tester le harnais à la place du produit ;
  - ajouter un test que la CI ne lance pas, sans le dire.
- Un kill probabiliste n'est pas un kill : épingle les valeurs frontières exactes.
- Chaque mutant manqué est tué par un test, ou justifié à côté du code, dans ton couloir
  ([vérification](docs/verification.md#mutants-justifiés)).
- Une suite se lance une seule fois, avec la sortie redirigée dans un log. Lis le vrai code de
  sortie.
- La section `## Tests` de la PR n'est jamais vide.
- Une limite connue se corrige, elle ne s'accepte pas.

## Git et GitHub

- Commits au format Conventional Commits, en anglais : `type(scope): subject`. Le sujet est à
  l'impératif, commence par une minuscule et n'a pas de point final ; l'en-tête fait 100
  caractères au plus.
- Aucune ligne `Co-Authored-By`, ni aucune mention d'un agent, dans les commits et les PR.
- Jamais de commit sur `main`, jamais de push forcé sur une branche partagée.
- Ne touche jamais une branche que tu n'as pas créée (celles de WardenPro en particulier).
- Un ticket assigné à un humain n'est jamais confié à un agent.
- N'active jamais Auto-fix sur une PR.
- PR de 400 lignes de diff au plus hors tests, et de 800 au plus tests compris, sans compter les
  fichiers générés (lockfiles, wrapper et métadonnées de Gradle, `project.pbxproj`). Ce qui
  compte comme test : [décision 0022](docs/decisions/0022-taille-des-pr.md).

## Sécurité et vie privée

- Jamais de secret dans le dépôt : `.env`, jetons, cookies, profils de navigateur. La clé
  Météo-France vit seulement dans les secrets GitHub.
- Les traces GPS sont des données personnelles : elles restent sur le téléphone. Une trace ne
  devient une fixture qu'anonymisée, et avec l'accord de son auteur.
- Pour ouvrir une page, lire un site ou tester l'app web : seulement le navigateur intégré de
  l'app Claude (outils `mcp__Claude_Browser__*`), jamais l'extension Claude in Chrome. S'il
  échoue, arrête-toi et dis-le.

## Rapport de fin

Il va dans la description de la PR. Il est court et suit un format fixe :
- les fichiers changés ;
- les tests ajoutés et le sabotage fait ;
- le résultat de `verify` et de la mutation ;
- ce qui n'est pas vérifié ;
- les demandes de changement de contrat.

Ne recopie jamais un fichier dans le rapport.
