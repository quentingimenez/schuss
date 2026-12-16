# Les fixtures dorées

Ce dossier fige chaque version des contrats, une fixture par contrat et par version. Rien n'y
change une fois mergé : une nouvelle version d'un contrat ajoute sa propre fixture, à côté des
autres. Voir [`CLAUDE.md`](../../CLAUDE.md), « Les contrats ».

[`scripts/ci/golden.mjs`](../../scripts/ci/golden.mjs) le vérifie, depuis la base commune de
`HEAD` et `origin/main`, dans les commits comme dans l'arbre de travail : une PR ne peut
qu'ajouter ici des fichiers ordinaires. Ce README peut changer, pour lister la nouvelle fixture,
mais pas disparaître.

- `api-v1.sha256` : l'empreinte de l'API 1 du cœur, le sha256 de
  [`contracts/schuss.udl`](../../contracts/schuss.udl) sans ses commentaires, ses espaces
  réduites à une. `scripts/tests/core-api.test.mjs` la compare à l'UDL : un changement de l'API
  sans nouvelle version échoue.
