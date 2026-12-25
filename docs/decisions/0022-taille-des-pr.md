# 0022 : la limite de taille d'une PR compte les tests à part

- Date : 26 décembre 2026
- Statut : accepté. Remplace la taille que citent la
  [décision 0006](0006-ouverture-des-couloirs.md) (« ses 400 lignes ») et les fiches de tâche
  déjà écrites.

## Contexte

Une PR faisait 400 lignes de diff au plus, sans compter les fichiers générés. Or chaque PR paie
un coût fixe, quelle que soit sa taille : la vérification et la mutation dans Coder, la relecture
par un agent indépendant, la vérification de l'orchestrateur, la CI, puis le merge, une PR à la
fois.

Le projet écrit les tests d'abord, et ils pèsent plus que le code. Les deux PR de la session
d'enregistrement le montrent : #149 (iOS) portait 134 lignes de code pour 266 de tests, #150
(Android) 130 pour 269.

## Choix

Une PR respecte deux limites, toutes deux sans compter les fichiers générés (lockfiles, wrapper
et métadonnées de Gradle, `project.pbxproj`) :

- 400 lignes de diff au plus hors tests ;
- 800 lignes de diff au plus, tests compris.

La règle se lit fichier par fichier. Compte comme test un fichier d'un dossier de tests :

- `tests/` (Rust, design, style, web, scripts) ;
- `src/test/` (Android, web) et `src/androidTest/` (Android) ;
- `Tests/`, `SchussTests/` et `SchussUITests/` (iOS) ;
- `e2e/` (web), et un fichier `*.test.*` posé à côté du code.

Tout le reste compte comme du code : le produit, les workflows, les scripts, la documentation,
`fixtures/`, les cibles et les graines du fuzz. Un test écrit dans un fichier du produit
(`#[cfg(test)]` en Rust) compte donc comme du code.

Trois choses ne changent pas :

- Les tests se relisent comme le code. Les interdits de
  [ce que chaque test doit prouver](../../CLAUDE.md#ce-que-chaque-test-doit-prouver) valent ligne
  pour ligne, et la relecture indépendante lit toute la PR.
- Une PR reste une seule chose : on ne regroupe pas deux sujets parce que la place le permet.
- Les fichiers générés restent hors du compte.

## Raison

La limite de 400 lignes coupait surtout des tests : l'enregistrement a été découpé en sept PR
sur Android et en six sur iOS, et chacune repaie le coût fixe. Compter les tests à part garde
petits les changements de code, là où la relecture trouve les erreurs de conception, sans payer
une PR de plus pour chaque suite de tests.

La seconde limite, 800 lignes, garde une PR lisible en une passe de relecture. C'est un choix,
pas une mesure : on la baissera si les relectures laissent passer des défauts.

## Conséquences

- La nouvelle taille vaut tout de suite, y compris pour les fiches de tâche déjà écrites, qui
  portent encore l'ancienne.
- L'orchestrateur peut regrouper les PR qui restent d'une tranche déjà découpée, quand deux
  d'entre elles forment un seul sujet. Les PR déjà ouvertes ne changent pas.
- La fiche de tâche et les consignes des agents portent la nouvelle taille.
