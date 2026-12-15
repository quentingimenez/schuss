# 0004 : la CI installe ses outils au lieu de tourner dans l'image Coder

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

Le plan prévoyait une seule image de conteneur pour la CI Linux et l'espace Coder, avec tous les
outils préinstallés, pour que `verify` rejoue exactement la CI et que rien ne s'installe à chaque
run.

L'image de l'espace (`.devcontainer/Dockerfile`) pèse plusieurs gigaoctets : Rust, Node,
cargo-nextest, cargo-deny, cargo-audit, cargo-mutants, actionlint, shellcheck. La CI devrait la
construire et la publier dans un registre, puis la télécharger à chaque job.

## Choix

- La CI tourne directement sur `ubuntu-24.04`. Chaque job installe seulement les outils qu'il
  utilise :
  - Rust, avec la version de `rust-toolchain.toml` ;
  - les outils cargo, en binaires précompilés (`taiki-e/install-action`) ;
  - actionlint et shellcheck, téléchargés et vérifiés par leur SHA-256.
- Les versions sont les mêmes que dans l'image Coder. Le test `xtask/tests/ci_pins.rs` échoue dès
  qu'une version diffère entre `.devcontainer/Dockerfile`, `rust-toolchain.toml` et les workflows.
- `cargo xtask verify` lance les mêmes commandes, avec les mêmes options, que les workflows ; un
  autre test (`verify::tests`) les compare ligne à ligne.

## Raison

La vitesse : télécharger quelques binaires précompilés prend quelques secondes, alors que tirer
une image de plusieurs gigaoctets prend une à deux minutes par job. Le cache de Rust
(`Swatinem/rust-cache`) garde la compilation d'un run à l'autre.

La garantie d'identité ne disparaît pas : elle passe des fichiers de l'image aux tests qui
comparent les versions et les commandes.

## Conséquences

- Une montée de version se fait dans le Dockerfile et dans les workflows, dans la même PR : sinon
  `ci_pins` échoue.
- Le système de base diffère : Debian 12 dans Coder, Ubuntu 24.04 dans la CI. Un écart lié au
  système lui-même (une bibliothèque C, par exemple) ne serait vu qu'en CI.
- Si ces écarts posent problème, ou si les outils deviennent trop longs à installer, l'image
  pourra être publiée sur le registre de GitHub et servir de conteneur aux jobs.
