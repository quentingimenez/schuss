# 0023 : `main` n'exige plus une branche à jour, celui qui merge rebase quand il le faut

- Date : 26 décembre 2026
- Statut : accepté. Remplace le mode strict de la protection de `main`, que décrivait
  [agents](../agents.md).

## Contexte

La protection de `main` exigeait que `ci-gate` soit vert sur une branche à jour avec `main` : le
mode strict. Chaque merge mettait donc toutes les autres PR en retard. Il fallait les rebaser une
à une, puis attendre de nouveau toute leur CI, même quand le merge touchait un autre couloir.

La file d'attente de merge de GitHub ferait ce travail, mais elle n'existe que pour les dépôts
d'une organisation, et `quentingimenez/schuss` est un dépôt personnel.

## Choix

Le mode strict est retiré de la règle de `main` (`strict_required_status_checks_policy` à
`false`). Rien d'autre ne change dans cette règle : les changements passent par PR, `ci-gate` est
obligatoire, le merge se fait par commit de merge, sans exception pour personne.

GitHub ne refuse plus une branche en retard. Celui qui merge une PR décide, l'orchestrateur le
plus souvent. Il regarde ce que `main` a reçu depuis la base de la branche, rangé par groupe :

- **Rust** : `core/`, `ffi/`, `wasm/`, `pipeline/` ;
- **une app** : `android/`, `ios/` ou `web/`, chacune son groupe ;
- **design** : `design/` et `style/`, hors `dist/` ;
- **contrats** : `contracts/`, `fixtures/`, `strings/`, `docs/specs/`, `docs/identite.md`,
  `design/dist/`, `style/dist/` ;
- **outillage commun** : `xtask/`, `.github/`, `scripts/`, `.devcontainer/`, `.cargo/`, `.husky/`
  et les fichiers de configuration de la racine (`Cargo.toml`, `Cargo.lock`…) ;
- **documentation** : le reste de `docs/`, les `CLAUDE.md`, les `.md` de la racine, les modèles
  de ticket et de PR de `.github/`.

Il rebase la branche, la revérifie et attend de nouveau `ci-gate` dans quatre cas :

1. `main` a reçu un changement dans un groupe que la PR touche ;
2. `main` a reçu un changement de l'outillage commun, ou la PR touche l'outillage commun et
   `main` a reçu un changement, quel qu'il soit : les tests de `xtask/` lisent des fichiers de
   tous les couloirs ;
3. `main` a reçu un changement des contrats et la PR touche autre chose que la documentation,
   ou la PR touche les contrats et `main` a reçu autre chose que de la documentation ;
4. la PR touche une app et `main` a reçu du Rust ou du design, ou l'inverse : les apps compilent
   les liaisons de `ffi/` et le Rust de `core/`, et lisent le style.

Sinon il merge la branche telle quelle. Deux apps différentes se mergent donc l'une après l'autre
sans rebase, comme une PR de documentation et une PR d'app.

Après chaque merge, les workflows des couloirs tournent tous sur `main`, sans filtre de chemins.
Celui qui a mergé lit leur résultat. Un workflow encore en cours n'empêche pas le merge suivant ;
un workflow rouge l'empêche : on répare `main` d'abord.

## Raison

Les couloirs ne partagent aucun fichier, sauf `Cargo.lock`. Un merge dans un couloir ne peut donc
casser la PR d'un autre couloir que par ce que ce couloir lit. Les quatre cas viennent des guides
des couloirs et des filtres de chemins de leurs workflows. Ils gardent le rebase là où un lien
existe et l'économisent ailleurs, le cas le plus fréquent quand les apps avancent en parallèle.

## Conséquences

- Le garde-fou n'est plus dans GitHub : qui a le droit de merger peut merger une branche en
  retard. La règle vaut pour quiconque merge, WardenPro compris.
- Deux PR vertes chacune de son côté peuvent casser `main` ensemble, si leur lien manque aux
  quatre cas. Les workflows de `main` le montrent : on répare `main` avant tout autre merge, et
  on ajoute le lien manquant à cette note.
- `ci-gate`, la mutation du diff et la nightly ne tournent pas au push sur `main` : après un
  merge, la preuve vient des seuls workflows des couloirs.
- Si cette règle laisse passer trop de casses, on remet le mode strict, ou on déplace le dépôt
  dans une organisation gratuite pour avoir la file d'attente de merge.
