# Les fixtures dorées

Ce dossier fige chaque version des contrats, une fixture par contrat et par version. Rien n'y
change une fois mergé : une nouvelle version d'un contrat ajoute sa propre fixture, à côté des
autres. Voir [`CLAUDE.md`](../../CLAUDE.md), « Les contrats ».

[`scripts/ci/golden.mjs`](../../scripts/ci/golden.mjs) le vérifie, depuis la base commune de
`HEAD` et `origin/main`, sur l'arbre final de la PR et sur l'arbre de travail :
- une PR ne peut qu'ajouter ici des fichiers ordinaires, sans `.gitattributes`, et sans jumeau
  qui ne diffère d'un autre que par la casse ou la forme Unicode ;
- chaque fixture reste `-text`, sans `filter`, `ident` ni `working-tree-encoding` (le
  `.gitattributes` de la racine) : aucune sortie, sur aucun système, n'en réécrit les octets ;
- ce README peut changer, pour lister la nouvelle fixture, mais pas disparaître ni changer de
  mode.

- `api-v1.sha256` : l'empreinte de l'API 1 du cœur, le sha256 de
  [`contracts/schuss.udl`](../../contracts/schuss.udl) sans ses commentaires, ses espaces
  réduites à une. `scripts/tests/core-api.test.mjs` la compare à l'UDL : un changement de l'API
  sans nouvelle version échoue.
