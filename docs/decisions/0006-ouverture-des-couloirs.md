# 0006 : l'orchestrateur ouvre chaque couloir avant sa première tâche

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

Un couloir n'écrit que dans ses dossiers. Mais un couloir qui démarre a besoin de fichiers qui
ne sont pas à lui :
- un workflow filtré par chemins, dans `.github/workflows/` ;
- une étape de `cargo xtask verify`, dans `xtask/` ;
- ses outils dans l'image Coder, dans `.devcontainer/Dockerfile` ;
- son `CLAUDE.md`.

Ces fichiers changent ensemble. Le test anti-divergence refuse une commande de workflow
qu'aucune étape ne rejoue, et `ci_pins` une version d'outil qui diffère entre l'image et la CI.
Si chaque tâche de la vague 1 les touchait, sept agents écriraient en même temps dans
`xtask/src/verify.rs` et dans le Dockerfile.

## Choix

- Avant la vague 1, l'orchestrateur ouvre chaque couloir dans sa propre PR. Elle contient :
  - le squelette du dossier (crate, projet Gradle, package Swift, app Vite) et sa commande
    d'entrée ;
  - un premier vrai test, qui échoue avant le squelette ;
  - le workflow du couloir, filtré par chemins, et l'étape de `verify` qui le rejoue ;
  - les outils du couloir dans `.devcontainer/Dockerfile`, aux versions des workflows ;
  - le `CLAUDE.md` du couloir : ses commandes, ses outils de test et de mutation, ce qu'il lit.
- Ces PR se mergent l'une après l'autre : core, pipeline, ffi, design, web, android, puis ios.
- Les tâches de la vague 1 partent ensuite en parallèle, et chacune n'écrit que dans son
  couloir.
- Un couloir qui a besoin d'un nouvel outil ou d'une nouvelle étape le demande dans son rapport
  de fin, comme un changement de contrat.

## Raison

Les fichiers partagés n'ont qu'un auteur, et les tâches parallèles ne se gênent pas. Le test
anti-divergence et `ci_pins` restent verts à chaque merge, puisque chaque PR d'ouverture change
ensemble le workflow, l'étape et l'image.

## Conséquences

- La vague 1 démarre après ces sept PR.
- L'espace Coder se reconstruit après chaque PR d'ouverture qui ajoute un outil.
- Un workflow que `verify` ne peut pas rejouer (iOS, qui demande macOS) va dans `NOT_REPLAYED`
  avec sa raison, et sa PR le dit.
- Une PR d'ouverture peut dépasser 400 lignes (le wrapper Gradle, par exemple) : elle le dit et
  en donne la raison.
- `Cargo.lock` et `package-lock.json` sont à la racine et générés : un couloir qui ajoute une
  dépendance les change, et deux tâches de la vague 1 peuvent les changer en même temps. C'est
  la seule exception à « un fichier, un auteur ». Au rebase, l'orchestrateur reprend le
  lockfile de `main`, puis laisse `cargo` ou `npm install --package-lock-only` y ajouter les
  dépendances de la branche, sans monter les autres.
