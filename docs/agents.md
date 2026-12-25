# Organisation : agents et collaboration GitHub

Tout le projet est réalisé par des agents : un orchestrateur et des sous-agents. On parallélise
au maximum, et trois choses tiennent le fil :
- des **contrats écrits d'abord** ;
- des **dossiers qui n'ont qu'un seul propriétaire** ;
- un **tableau de bord unique** sur GitHub.

Les règles que chaque agent applique au quotidien sont résumées dans [CLAUDE.md](../CLAUDE.md).
La rigueur de test est dans [vérification](verification.md).

## Les rôles

- **L'orchestrateur** (la session principale) :
  - il tient le plan, écrit les contrats, les specs et les fiches de tâche ;
  - il lance les vagues, relit, intègre et merge ;
  - il ne code pas les fonctionnalités, et il est le seul à écrire dans les fichiers partagés :
    contrats, CI, `xtask/`, image Coder, `scripts/` et fichiers de la racine ;
  - il ouvre chaque couloir avant sa première tâche, lui-même ou par un seul agent à la fois
    ([décision 0006](decisions/0006-ouverture-des-couloirs.md)).
- **Un agent testeur par tâche** : avant l'implémentation, il écrit les tests rouges à partir
  de la spec, sur la branche de la tâche.
- **Un agent d'implémentation par tâche** : il travaille dans son propre worktree, sur la
  branche de la tâche, et n'écrit que dans les dossiers de son couloir.
- **Un agent de revue par PR**, en contexte neuf : il reçoit le diff, la spec et les contrats,
  mais pas le raisonnement de l'auteur, et fait un `/code-review`.
- **WardenPro**, le collaborateur humain, suit les mêmes règles que les agents : tickets,
  couloirs, PR, CI.
  - Un ticket assigné à un humain n'est jamais confié à un agent.
  - L'orchestrateur ne touche jamais une branche qu'il n'a pas créée.
  - Les PR de WardenPro passent aussi par la revue d'agent, et c'est lui qui les merge.
- **L'utilisateur**, pour les portes humaines :
  - le choix de l'identité visuelle ;
  - les essais sur son iPhone : installation par SideStore, écran verrouillé, sur les pistes ;
  - la validation de chaque jalon ;
  - les décisions qui changent le périmètre.

## Les couloirs

Deux agents n'écrivent jamais dans les mêmes fichiers. La table des couloirs, avec les dossiers
que chacun possède et ceux qu'il lit sans y toucher, est dans [CLAUDE.md](../CLAUDE.md#couloirs--un-dossier-un-seul-propriétaire).

Chaque couloir s'ouvre par une PR de l'orchestrateur, avant sa première tâche
([décision 0006](decisions/0006-ouverture-des-couloirs.md)). Ensuite, une tâche n'écrit que
dans son couloir. Seul `Cargo.lock` est partagé, et son conflit au rebase se règle comme le dit
la décision. Une tâche à qui il manque un outil, une étape ou une exception d'audit s'arrête et
le demande : l'orchestrateur l'ajoute sur `main` entre deux commandes dans Coder, puis la tâche
rebase.

## Les contrats d'abord

Ce sont eux qui permettent de travailler en parallèle.
- `contracts/bundle.schema.json` : le format du paquet d'une station, du pipeline vers les apps.
- `contracts/schuss.udl` : ce que le cœur Rust expose à Swift, Kotlin et au web.
- `contracts/api.openapi.yaml` : l'API du serveur (J5).
- `strings/fr.json` : tous les textes, avec le même ton partout. Ils sont générés vers les
  formats d'iOS, d'Android et du web.
- `design/dist/` : les jetons d'identité générés (CSS, Swift, Kotlin).
- `fixtures/` : la station de référence (un petit paquet), des traces GPX avec leurs stats
  attendues et des itinéraires attendus. Tous les couloirs se testent contre elles.
- `docs/specs/<fonction>.md` : pour chaque fonctionnalité, les écrans (maquettes), les clés de
  texte, les états et des critères d'acceptation identiques sur les trois plateformes.

Un changement de contrat passe uniquement par l'orchestrateur : il écrit une note dans
`docs/decisions/` et monte la version du contrat. Un agent qui a besoin d'un changement le
demande dans son rapport ; il ne le fait pas lui-même.

## Une tâche, une fiche

Chaque tâche est un ticket GitHub écrit avec le modèle « fiche de tâche », repris dans le brief
de l'agent. La fiche donne :
- le but et le couloir ;
- les fichiers permis et interdits ;
- les contrats et leur version, et la spec ;
- les critères d'acceptation et les tests à écrire en premier ;
- la commande de vérification : `projet run --copy <id> "…"`. Chaque agent a sa propre copie
  dans Coder, qui n'accepte qu'une commande à la fois par copie ;
- la taille visée : une PR de 400 lignes de diff au plus hors tests, et de 800 au plus tests
  compris, sans compter les fichiers générés ([décision 0022](decisions/0022-taille-des-pr.md)).

Le rapport de fin va dans la description de la PR (modèle de PR). Il est court et suit un format
fixe :
- les fichiers changés ;
- les tests ajoutés et le sabotage fait ;
- le résultat de `verify` et de la mutation ;
- ce qui n'est pas vérifié ;
- les demandes de changement de contrat.

Le rapport ne recopie jamais de fichier, pour que l'orchestrateur garde un contexte léger.

## Le cycle d'une vague

1. L'orchestrateur met à jour les contrats, les specs, les fixtures et les scénarios sur `main`,
   puis écrit les fiches.
2. Les tâches avancent en parallèle avec l'outil Workflow. Dans chaque tâche, l'agent testeur
   pousse d'abord les tests rouges, puis l'agent d'implémentation les fait passer sur la même
   branche. On compte environ 4 à 5 tâches par vague, avec leurs revues. La limite par défaut
   est d'une dizaine d'agents par workflow ; l'utilisateur peut la relever dans les réglages de
   l'app.
3. Chaque PR est revue par un agent indépendant ; l'auteur corrige.
4. L'orchestrateur intègre :
   - il relance lui-même `cargo xtask verify` dans Coder et relit les diffs ;
   - il merge une PR à la fois, comme décrit dans [Merger sans file d'attente](#merger-sans-file-dattente).
5. Point d'étape : le tableau de bord GitHub est à jour, et l'utilisateur fait les essais et
   validations prévus.

## Ne pas perdre le fil

- Le seul tableau de bord est sur GitHub : les tickets, les jalons, les étiquettes de couloir et
  un Project en vue tableau, visibles par l'utilisateur et par WardenPro. L'orchestrateur le
  relit avec `gh` au début de chaque vague et après chaque résumé de sa conversation.
- Un `CLAUDE.md` à la racine porte les règles communes à tous les agents. Chaque couloir a aussi
  le sien (`ios/CLAUDE.md`…).
- `docs/decisions/` : une note par décision (contexte, choix, raison).
- Les branches sont courtes : une vague se termine toujours mergée.
- Pour l'iPhone : on ne peut compiler iOS ni sur le PC ni dans Coder. L'agent pousse donc sa
  branche ; la CI macOS compile, teste et produit l'`.ipa` et les captures ; l'agent lit les
  journaux de la CI.

## Les portes de qualité

De la tâche jusqu'à `main` :
1. L'agent : tests d'abord, sabotage, `verify` et mutation du diff dans Coder.
2. La revue indépendante.
3. L'orchestrateur relance `verify` lui-même, relit le diff et contrôle le respect des contrats.
   Le « tout est vert » d'un agent ne suffit jamais.
4. La CI GitHub, obligatoire pour merger sur `main` (protection de branche).
5. L'utilisateur : essais sur appareil et validation de l'expérience, à chaque point d'étape.

## GitHub : le dépôt et la collaboration

- Dépôt public `quentingimenez/schuss`, où WardenPro est invité comme collaborateur. Sur un
  dépôt personnel, GitHub n'a qu'un seul rôle de collaborateur : c'est le plus proche de
  Maintain. Il peut pousser, gérer les tickets et les PR, et merger par PR, mais pas toucher aux
  réglages ni aux règles.
- Sur GitHub, il faut :
  - un modèle de ticket « fiche de tâche » et un modèle de PR avec le rapport de fin ;
  - les étiquettes de couloir, les jalons J0 à J5 et un Project.

  Une PR ferme son ticket (`Closes #12`).
- Les merges se font par **commit de merge, comme dans LiveChat**. Ainsi le commit de tests
  rouges, celui qui les fait passer et les preuves de sabotage écrites dans les commits restent
  dans l'historique de `main`.
- Tous les commits suivent Conventional Commits : un hook commitlint en local, vérifié aussi en
  CI. Les branches sont supprimées après merge.

## La protection de `main`

Un ensemble de règles GitHub, sans exception pour personne, même pas pour le propriétaire.
- Les changements passent uniquement par PR. Aucune approbation humaine n'est exigée, mais
  toutes les conversations de revue doivent être résolues.
- Le contrôle `ci-gate` doit être vert. GitHub n'exige plus une branche à jour avec `main` :
  l'orchestrateur rebase quand il le faut
  ([décision 0023](decisions/0023-merge-sans-mode-strict.md)).
- Pas de push forcé ni de suppression de `main`.
- La sécurité du dépôt :
  - les secrets sont détectés et bloqués au push ;
  - les alertes Dependabot sont actives ;
  - les Actions ont des droits en lecture seule par défaut ;
  - la CI d'une PR venue d'un fork demande une approbation.

## Une CI stricte et rapide

- **Le parallélisme** : un workflow par chaîne d'outils, filtré par chemins, et tous les jobs
  partent en même temps. `rust.yml` couvre tous les crates du workspace (core, pipeline, ffi,
  wasm) et tourne sur chaque PR, sans filtre : tous les couloirs lisent le cœur
  ([décision 0007](decisions/0007-coeur-no-std.md)). `ffi.yml` (liaisons, tests wasm sous
  Node, bibliothèques d'iOS) tourne aussi sur chaque PR, pour la même raison
  ([décision 0009](decisions/0009-couloir-ffi.md)). Design, web, android et ios ont chacun le
  leur. Un changement dans `contracts/` ou `fixtures/` relance tous
  les couloirs.
- **Un seul contrôle exigé, `ci-gate`**, repris tel quel de LiveChat :
  - il attend tous les contrôles réellement créés pour le dernier commit de la PR, et ne passe
    que s'ils sont tous terminés et verts ;
  - un couloir non lancé ne bloque donc pas le merge ;
  - il attend aussi la sentinelle `repo checks (<base>)` de la base actuelle de la PR. Les
    contrôles d'une PR empilée sont calculés pour son ancienne base : quand elle passe sur
    `main` sans nouveau commit, ils ne comptent plus. Le seul remède : rebaser la branche sur
    sa nouvelle base, puis pousser. Fermer puis rouvrir la PR n'en est pas un : les contrôles
    de l'ancienne base, annulés ou rouges, restent sur le commit. S'il ne trouve que les
    sentinelles d'autres bases, le gate échoue au bout d'une minute et dit de rebaser ;
  - il relit la PR au départ : la relance d'un ancien run garde l'événement de son premier
    run, et échoue si la PR a changé de commit ou de base depuis ;
  - ses scripts de décision viennent de la branche de base, jamais de la PR ;
  - ils sont eux-mêmes testés par `node --test`.
- **Les jobs** :
  - Rust : fmt, clippy `-D warnings`, nextest, doctests, graines du fuzz, `cargo deny` et
    `cargo audit` bloquants (avec des exceptions identiques dans les deux), les mêmes contrôles
    dans chaque workspace de fuzz (`fuzz-check`), un job MSRV, et la mutation du diff ;
  - web (`web.yml`) : format, lint avec les types, types, Vitest, build, Playwright avec axe,
    l'audit npm de son lockfile, et sur une PR, Stryker sur le diff
    ([décision 0011](decisions/0011-couloir-web.md)) ; Bombadil, en avertissement, à la
    vague 1 ;
  - android (`android.yml`, `android-emulator.yml`) : la tâche `verify` de Gradle (ktlint,
    Android Lint, tests JVM, captures de Paparazzi, build debug et ses ABI, tests instrumentés
    compilés, contrôle des versions corrigées des outils du build), puis
    ([décision 0013](decisions/0013-couloir-android.md)) :
    - OSV-Scanner (épinglé par SHA-256) sur les lockfiles ;
    - sur une PR, Pitest sur les lignes changées d'`android/core` et d'`android/strings`, à tuer
      ou justifier ;
    - l'émulateur sur l'API la plus ancienne prise en charge (26) et celle que vise l'app (37),
      en clair et en sombre, avec l'Accessibility Test Framework ;
    - le contrôle par empreinte du wrapper Gradle et de toutes les dépendances ;
  - iOS (`ios.yml`), seulement si `ios/`, `ffi/`, `core/`, les contrats, les fixtures, les
    jetons, le style généré de la carte ou les textes changent
    ([décision 0014](decisions/0014-couloir-ios.md)) :
    - sous Linux, le format et les tests de `ios/SchussKit`, que `verify` rejoue ;
    - sur macOS : build, XCTest, XCUITest et son audit d'accessibilité, captures en clair et en
      sombre, et sur une PR, Muter ;
    - l'`.ipa` non signé et les captures en artefacts ;
  - contrats : schémas valides, fixtures dorées intactes, fichiers générés à jour ;
  - design (`design.yml`) : le test de contraste, `design/dist/` à jour, l'audit npm de son
    lockfile, et sur une PR, Stryker sur les lignes changées ;
  - commitlint, `actionlint`, et l'audit des dépendances npm, bloquant (avec sa liste
    d'exceptions justifiées).
- **La vitesse** :
  - la CI installe les outils de chaque job en binaires précompilés, aux mêmes versions que
    l'image de l'espace Coder ; un test compare ces versions, et `verify` rejoue exactement les
    commandes de la CI ([décision 0004](decisions/0004-ci-sans-image-commune.md)) ;
  - des caches pour Rust, Gradle, npm et SPM ;
  - un nouveau push annule le run précédent de la même PR ;
  - durées visées : moins de 8 minutes pour un couloir Linux, moins de 20 minutes pour iOS.
    Chaque job a un délai maximal.
- **La rigueur** : des versions figées partout (`--locked`, toolchains, actions épinglées par
  SHA), des permissions minimales, et Dependabot une fois par semaine avec ses mises à jour
  groupées.
- **La nuit** (jamais un contrôle de merge, comme dans LiveChat) :
  - le fuzz, 45 s par cible (`nightly.yml`) ;
  - la mutation complète de `design/`, dans son propre job (`nightly.yml`) ;
  - la mutation par zone, mesurée contre la baseline ;
  - les tests ignorés inventoriés ;
  - les budgets chiffrés ;
  - les builds complets iOS et Android.
- **Les limites de l'offre gratuite** : 20 jobs en même temps, dont 5 sur macOS. Ce sont elles
  qui fixent la taille des vagues.

## Merger sans file d'attente

La file d'attente de merge de GitHub n'existe que pour les dépôts d'une organisation. Le mode
strict, une branche à jour avec `main`, obligeait à rebaser toutes les PR après chaque merge : il
est retiré ([décision 0023](decisions/0023-merge-sans-mode-strict.md)).
- L'orchestrateur merge une PR à la fois, par commit de merge. Pour une vague, il suit l'ordre
  contrats → core → ffi → apps, les couloirs rapides d'abord et iOS en dernier.
- Avant chaque merge, il regarde ce que `main` a reçu depuis la base de la branche. Il rebase,
  revérifie et attend de nouveau `ci-gate` dans les quatre cas de la décision 0023, qui valent
  dans les deux sens. Sinon il merge la branche telle quelle.
- Après chaque merge, il lit les workflows lancés sur `main`. Un workflow rouge bloque le merge
  suivant : on répare `main` d'abord.
- WardenPro suit la même règle quand il merge ses PR.
- Les couloirs ne partagent qu'un fichier, `Cargo.lock`, dont le conflit se règle comme le dit
  la [décision 0006](decisions/0006-ouverture-des-couloirs.md).
- Si cette règle laisse passer trop de casses, on remettra le mode strict, ou on déplacera le
  dépôt dans une organisation gratuite pour avoir la file d'attente de merge.

## Les accords donnés par l'utilisateur (pour Schuss seulement)

Sans eux, les agents ne peuvent pas travailler : l'iPhone ne se compile que dans la CI. En
acceptant le cadrage, l'utilisateur a autorisé l'orchestrateur à :
- créer le dépôt public `quentingimenez/schuss`, envoyer l'invitation de collaborateur à
  WardenPro, et poser les règles et réglages décrits ci-dessus ;
- créer les tickets, étiquettes, jalons et le Project ;
- committer et pousser les branches de travail des agents, et ouvrir leurs PR ;
- mettre ces PR à jour, corriger leur CI, puis les merger (commit de merge) une fois les portes
  1 à 4 passées. Ses validations restent aux points d'étape.

Ailleurs, ses règles restent les mêmes. Pas de ligne `Co-Authored-By` ni de mention d'agent dans
les commits et les PR, et jamais d'Auto-fix.
