# 0012 : les couloirs web, android et ios s'ouvrent en parallèle

- Date : 16 décembre 2026
- Statut : accepté. Remplace, pour ces trois couloirs, « L'ordre » de la
  [décision 0006](0006-ouverture-des-couloirs.md). Sa règle « branche à jour » est remplacée
  par la [décision 0023](0023-merge-sans-mode-strict.md).

## Contexte

La [décision 0006](0006-ouverture-des-couloirs.md) fait écrire, vérifier et merger les PR
d'ouverture l'une après l'autre : core, pipeline, ffi, design, web, android, puis ios. Les cinq
premières sont mergées, ou en cours pour le web. L'utilisateur a demandé le 16 décembre 2026
d'ouvrir le web, android et ios en même temps, une fois en place la garde de Stryker
([vérification](../verification.md#mutants-justifiés)).

L'ordre de 0006 suivait les dépendances : un couloir ne s'ouvre qu'une fois ouverts ceux qu'il
lit. Les trois apps lisent les contrats, `design/dist/`, `strings/` et les liaisons de ffi, tous
sur `main`. Aucune ne lit les deux autres.

## Choix

**Trois agents, trois worktrees, trois copies Coder.** Chaque ouverture garde le contenu que
fixe 0006 : squelette, premier vrai test, toutes les étapes du jalon 0, leur reprise dans
`verify`, les outils de l'image et son `CLAUDE.md`. Les numéros de décision sont réservés : 0011
pour le web, 0013 pour android, 0014 pour ios.

**Une reconstruction de l'image pour deux couloirs.** Android a besoin du JDK, du SDK et du NDK
d'Android, de Gradle et de cargo-ndk dans l'image Coder ; ios, de Swift pour Linux, pour lancer
`swift test` sur `ios/SchussKit` (le reste d'iOS ne tourne que sur la CI macOS). Chaque agent
écrit ses lignes du Dockerfile, puis s'arrête avant les étapes qui en ont besoin.
L'orchestrateur reconstruit l'espace une seule fois, avec les lignes du web, d'android et d'ios,
quand aucun `verify` n'y tourne : une reconstruction arrête tout ce qui tourne dans l'espace.

**Merger une PR à la fois.** La règle « branche à jour » reste. Les trois PR écrivent dans les
mêmes fichiers de l'orchestrateur : `xtask/src/verify.rs`, `xtask/tests/ci_pins.rs`,
`.devcontainer/Dockerfile`, `docs/verification.md`, `docs/agents.md` et le `CLAUDE.md` de la
racine. La première prête est mergée ; les suivantes rebasent sur `main`, règlent ces conflits,
relancent `verify --mutants` et repassent la CI avant leur merge.

## Conséquences

- La vague 1 démarre couloir par couloir, dès que le couloir est ouvert (changé le 16 décembre
  2026, quand l'utilisateur a demandé d'enchaîner les étapes jusqu'à la v1). Core, pipeline,
  ffi, design et web partent sans attendre android et ios : aucune de leurs tâches ne lit ces
  deux couloirs, ni n'écrit dans leurs fichiers. Android et ios prennent leur tâche de la vague 1
  à leur merge. La vague 2, l'intégration, attend la fin de toutes les tâches de la vague 1.
- iOS se vérifie sur la CI macOS de sa PR : son agent pousse sa branche et ouvre une PR en
  brouillon pour lire ses journaux. L'orchestrateur seul la passe en prête puis la merge.
- Trois `verify` peuvent tourner en même temps dans l'espace : chacun dans sa copie, et le web sert
  ses tests de bout en bout sur un port libre, pas sur un port fixe.
