# Les fixtures dorées de la version 1

Ce dossier fige la version 1 des contrats. Rien n'y change une fois mergé : une version
suivante a son propre dossier (`golden-v2/`). Voir [`CLAUDE.md`](../../CLAUDE.md), « Les
contrats ».

- `api.sha256` : l'empreinte de l'API 1 du cœur, le sha256 de
  [`contracts/schuss.udl`](../../contracts/schuss.udl) sans ses commentaires, ses espaces
  réduites à une. `scripts/tests/core-api.test.mjs` la compare à l'UDL : un changement de l'API
  sans nouvelle version échoue.
