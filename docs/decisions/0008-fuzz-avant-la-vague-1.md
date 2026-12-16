# 0008 : l'étape du fuzz et la nightly avant la vague 1

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

Le cœur et le pipeline lisent des données non fiables : chacun aura une cible de fuzz dès la
vague 1, dans `<couloir>/fuzz/`, un workspace cargo à lui
([`core/CLAUDE.md`](../../core/CLAUDE.md), [`pipeline/CLAUDE.md`](../../pipeline/CLAUDE.md)).
La [décision 0007](0007-coeur-no-std.md)
prévoyait d'ajouter `cargo deny`, `cargo audit` et la nightly « avec la première cible ». Mais
cette première cible arrive dans une tâche de la vague 1, qui n'écrit que dans son couloir
([décision 0006](0006-ouverture-des-couloirs.md)) : elle devrait s'arrêter pour demander l'étape.
Cette décision remplace « avec la première cible » de la décision 0007.

## Choix

**Une étape pour tous les couloirs Rust, avant la vague 1.** `cargo xtask fuzz-check`
(`xtask/src/fuzz.rs`) est une étape de `verify` et un job de `rust.yml`, avec la même ligne. Il
parcourt l'arbre, sauf `target/`, `node_modules/` et les dossiers cachés. Chaque
`<dossier>/fuzz/Cargo.toml` sous un dossier de la racine est un workspace de fuzz ; une crate de
fuzz ailleurs (`core/sub/fuzz/`, `fuzz/`, `core/Fuzz/`) fait échouer l'étape, qui la nomme. Pour
chaque workspace, sur la toolchain stable et depuis la racine :
- chaque fichier de `fuzz_targets/` est le `path` d'un `[[bin]]`, chaque `[[bin]]` a des graines
  non vides dans `seeds/<nom>/`, et chaque dossier de `seeds/` a son `[[bin]]` ;
- `cargo fmt` et `cargo clippy --all-targets --locked -- -D warnings`, avec `--manifest-path`,
  sur les features par défaut, comme `cargo fuzz build` ;
- `cargo deny` avec le `deny.toml` de la racine, et `cargo audit` sur son `Cargo.lock`.

Il échoue sur un workspace sans `Cargo.lock`, ou sans `[workspace]` : cargo le mettrait dans le
workspace de la racine. `cargo fuzz init` n'écrit ni l'un ni l'autre, ni `license` : le couloir
les ajoute. Une racine qui liste un workspace de fuzz qui a son `[workspace]`, cargo
la refuse lui-même, avant que `cargo xtask` démarre. Sans workspace de fuzz, l'étape passe et le
dit : `PASS fuzz-check (0 fuzz workspaces)`.

`libfuzzer-sys` compile sur la toolchain stable : son script de build construit libFuzzer avec le
compilateur C++ de l'image Coder (g++ 12) et du runner. `deny.toml` admet la licence NCSA, celle
de libFuzzer, pour la seule crate `libfuzzer-sys` : une dépendance de l'app sous NCSA reste
refusée.

**La nightly** (`.github/workflows/nightly.yml`), chaque nuit et à la demande, lance
`cargo xtask fuzz --seconds 45` : chaque cible de `cargo fuzz list`, 45 s, sur la toolchain
`nightly-2026-12-15`, depuis ses graines (`<couloir>/fuzz/seeds/<cible>/`), vers son corpus
ignoré par git. Une cible sans graine échoue. Un crash fait échouer la nuit, et ses entrées
partent en artefact. La nightly n'est jamais un contrôle de merge : elle est dans `NOT_REPLAYED`.

**L'espace Coder** a la même toolchain nightly et cargo-fuzz 0.13.2, pour fuzzer dans l'espace ;
`ci_pins` compare leurs versions dans `nightly.yml`, le Dockerfile et `xtask::fuzz::NIGHTLY`.

## Conséquences

- Une tâche de la vague 1 n'ajoute que `<couloir>/fuzz/` : sa cible, son `Cargo.lock`, ses
  graines, et le test de son couloir qui les rejoue sur la toolchain stable. Aucun travail de CI.
- `verify` a quatorze étapes, seize avec `--mutants`.
- Une nuit rouge se documente, se justifie ou se corrige
  ([vérification](../verification.md#la-nuit)) : chaque crash devient une graine et un test de
  son couloir.
