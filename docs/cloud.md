# Sessions cloud de Claude Code

Une session cloud tourne dans une machine d'Anthropic, pas sur le PC : elle continue quand le PC
est éteint. Elle n'a ni Coder ni le devcontainer. Ses outils viennent d'un **environnement**, que
l'utilisateur crée une fois dans l'app, et de [`scripts/cloud/setup.sh`](../scripts/cloud/setup.sh),
qui y installe les outils de `cargo xtask verify --mutants` aux versions de
`.devcontainer/Dockerfile`. `xtask/tests/ci_pins.rs` tient les deux égaux.

**État : préparé, jamais essayé dans une vraie session cloud.** Ce qui a été essayé, et où, est
dit [plus bas](#ce-qui-est-essayé-et-ce-qui-ne-lest-pas).

## Créer l'environnement

Dans l'app, une seule fois :

1. Sous la zone de message, ouvrir le sélecteur d'environnement, puis **Environments** et
   **New environment**. Dans l'app de bureau : **Runs on**, puis **Cloud**.
2. Le nommer `schuss`.
3. **Network access** : garder **Limited** et **Allow package managers** coché. Dans
   **Allowed domains**, coller la liste [des domaines](#les-domaines-à-autoriser), un par ligne.
4. **Setup script** : **Choose file**, puis `scripts/cloud/setup.sh` (ou coller son contenu).
5. **Environment variables** : coller le bloc [des variables](#les-variables).
6. **Add environment**.

Le script tourne en root, avant la session. D'après la documentation de Claude Code, son
résultat est gardé environ deux jours s'il finit en moins de 5 minutes, et refait quand le script
ou la liste des domaines change. Relancé, il saute une étape dont les versions n'ont pas changé.
S'il échoue, il nomme l'étape et montre la fin de son journal (`/var/log/schuss-cloud-setup/`).

## Les domaines à autoriser

À coller dans **Allowed domains**. La liste par défaut d'un environnement ne les a pas, d'après
la documentation de Claude Code lue le 25 décembre 2026 :

```text
dl.google.com
download.swift.org
cdn.playwright.dev
playwright.download.prss.microsoft.com
api.osv.dev
```

| Domaine | Outil qui en a besoin |
|---|---|
| `dl.google.com` | `sdkmanager` et le SDK Android (script) ; le dépôt Maven de Google (Gradle) |
| `download.swift.org` | Swift pour Ubuntu 24.04 (script) |
| `cdn.playwright.dev`, `playwright.download.prss.microsoft.com` | le navigateur de Playwright (script) |
| `api.osv.dev` | OSV-Scanner, l'étape `android-audit` |

Le script et `verify --mutants` joignent quatorze autres hôtes, tous dans la liste par défaut :
`github.com` et `release-assets.githubusercontent.com` (le JDK, les outils cargo, actionlint,
shellcheck, OSV-Scanner, Gradle, la base d'avis de RustSec), `static.rust-lang.org` (rustup et
Rust), `nodejs.org`, `registry.npmjs.org`, `index.crates.io`, `static.crates.io`,
`repo.maven.apache.org`, `plugins.gradle.org`, `plugins-artifacts.gradle.org`,
`services.gradle.org`, `storage.googleapis.com`, `archive.ubuntu.com` et `security.ubuntu.com`.
Les dix-neuf viennent du journal d'un proxy, pendant un essai sans autre accès au réseau.

## Les variables

À coller dans **Environment variables** :

```text
RUSTUP_HOME=/usr/local/rustup
CARGO_HOME=/usr/local/cargo
JAVA_HOME=/opt/jdk
ANDROID_HOME=/opt/android-sdk
ANDROID_NDK_HOME=/opt/android-sdk/ndk/28.2.13676358
ANDROID_NDK_ROOT=/opt/android-sdk/ndk/28.2.13676358
PLAYWRIGHT_BROWSERS_PATH=/opt/ms-playwright
BASH_MAX_TIMEOUT_MS=14400000
```

- Les sept premières disent aux outils où le script a tout installé. Sans `RUSTUP_HOME`, `cargo`
  ne trouve pas son Rust.
- `BASH_MAX_TIMEOUT_MS` permet à une commande de durer quatre heures. Sans elle, une commande en
  arrière-plan s'arrête au bout de deux heures au plus.
- **Pas de `PATH` à régler.** L'image a Node 22 par défaut et un Node 24 dans `/opt/node24/bin` ;
  le script installe Node 24.24.0 dans `/opt/node` et en fait la commande `node` : il le lie dans
  `/usr/local/bin`, et remplace par un lien une commande du même nom trouvée avant sur le `PATH`
  (l'ancienne reste à côté, en `.image`). Il fait de même pour `cargo`, `java`, `swift` et les
  autres.

## Travailler dans une session cloud

La première commande d'une session dit si l'environnement est le bon :

```sh
bash scripts/cloud/setup.sh --check
```

Elle n'installe rien. Elle sort avec 0 quand chaque outil répond avec sa version et que les
variables sont là ; sinon elle marque `FAIL` ce qui manque. Si elle dit qu'un autre `node` passe
devant, préfixer les commandes de `PATH=/opt/node/bin:$PATH`.

Ce qui change pour un orchestrateur :

- **Pas de Coder, pas de devcontainer.** `verify` tourne dans la session, à la racine du dépôt :

  ```sh
  schuss-jvm cargo xtask verify
  ```

  ```sh
  git add -N . && schuss-jvm cargo xtask verify --mutants
  ```

  Les lancer en arrière-plan, avec un délai explicite (`timeout`) : sans lui, une commande en
  arrière-plan s'arrête au bout de 30 minutes. Rediriger la sortie dans un journal et lire le
  vrai code de sortie.
- **`schuss-jvm` devant toute commande qui lance Gradle.** Une JVM ne lit pas `https_proxy` et
  ne sait pas donner ses identifiants au proxy de la session. `schuss-jvm`, que le script
  installe, ouvre un relais local qui les ajoute, le temps de la commande ; ils restent en
  mémoire. Sans proxy, il lance seulement la commande.
- **`gh api` à la place de `gh pr` et `gh issue`.** Le proxy GitHub refuse GraphQL, donc
  `gh pr merge`, `gh pr checks`, `gh pr create` et `gh issue comment` ; l'API REST passe, pour le
  dépôt de la session seulement. Les appels sont [ci-dessous](#les-appels-github).
- **Pas de push forcé, donc pas de rebase d'une branche poussée.** Dans les quatre cas de la
  [décision 0023](decisions/0023-merge-sans-mode-strict.md) où une branche doit être rebasée, elle
  se met à jour par un merge de `main` (`update-branch`).
- **Le merge demande l'accord d'un humain.** Le mode Auto d'une session cloud bloque le merge
  d'une PR qu'aucun humain n'a approuvée : l'utilisateur approuve la PR sur GitHub, ou la merge.
- **Pas de ménage.** Le proxy refuse de supprimer une branche et de pousser un tag.
- **Pousser tôt.** Une machine au repos est mise en pause, puis peut être supprimée : les commits
  pas poussés et les fichiers modifiés sont alors perdus.
- **Une petite machine** : 4 cœurs, 16 Go de mémoire, 30 Go de disque. Les outils en prennent 9,
  et un `verify` complet en ajoute 9 (7 dans le dépôt, 2 pour Gradle). Une seule commande lourde
  à la fois.
- **iOS** : comme dans Coder, seul `ios/SchussKit` se teste ; l'app se compile dans la CI macOS.
- **Pas de navigateur de l'app Claude.** L'app web se teste par ses tests (`web-e2e`).

### Les appels GitHub

`<n>` est le numéro de la PR ou du ticket, `<sha>` le commit de tête de la PR.

```sh
# Lire la PR : son commit de tête et son état de merge (clean, behind, blocked, dirty).
gh api repos/quentingimenez/schuss/pulls/<n> --jq '{sha: .head.sha, state: .mergeable_state}'

# Lire les contrôles du commit de tête, puis ci-gate seul.
gh api 'repos/quentingimenez/schuss/commits/<sha>/check-runs?per_page=100' \
  --jq '.check_runs[] | "\(.name) \(.status) \(.conclusion)"'
gh api 'repos/quentingimenez/schuss/commits/<sha>/check-runs?check_name=ci-gate' \
  --jq '.check_runs[0] | "\(.status) \(.conclusion)"'

# Merger par commit de merge, seulement si la tête est encore <sha> (409 sinon).
gh api -X PUT repos/quentingimenez/schuss/pulls/<n>/merge -f merge_method=merge -f sha=<sha>

# Mettre la branche à jour avec main, seulement si la tête est encore <sha> (422 sinon).
gh api -X PUT repos/quentingimenez/schuss/pulls/<n>/update-branch -f expected_head_sha=<sha>

# Commenter un ticket ou une PR.
gh api -X POST repos/quentingimenez/schuss/issues/<n>/comments -f body='…'

# Ouvrir une PR, le rapport de fin dans un fichier.
gh api -X POST repos/quentingimenez/schuss/pulls -f title='…' -f head=<branche> -f base=main \
  -F body=@rapport.md
```

`gh pr checks --watch` n'existe pas ici : attendre `ci-gate` par une boucle en arrière-plan, qui
relit le contrôle toutes les minutes et s'arrête quand son `status` vaut `completed`.

## Ce qui est essayé, et ce qui ne l'est pas

Essayé le 25 décembre 2026 sur le PC, dans des conteneurs `ubuntu:24.04` neufs, en root, limités
à 4 cœurs et 16 Go :

- le script installe tout en 51 secondes et sort avec 0 ; relancé, il saute tout en une seconde ;
- une somme de contrôle fausse arrête son étape, qui est nommée, et rien de l'archive n'est
  installé ; la relance reprend à cette étape ;
- dans un conteneur qui a déjà un autre `node` en tête du `PATH`, le Rust et le Java d'apt, les
  versions du script passent devant ;
- derrière un proxy qui exige des identifiants, sans autre accès au réseau, le script passe, puis
  `schuss-jvm cargo xtask verify --mutants` sur un clone du dépôt : 40 étapes passées, 5 sautées,
  0 échec. Ce sont les 39 étapes de `verify` de ce jour-là et `mutants`. Les cinq autres mutations
  sont sautées parce que le diff ne touchait pas leurs dossiers : Stryker et PIT n'ont pas tourné ;
- `verify` prend 6 minutes sur un dépôt neuf.

Pas essayé, parce que seule une vraie session cloud le dit :

- l'image réelle : ses outils déjà là, son `PATH`, son utilisateur, la place libre sur son disque ;
- son proxy : la forme de ses identifiants, leur durée, un certificat qu'il signerait lui-même ;
- le proxy GitHub : les appels REST ci-dessus, et le `git fetch` de la base d'avis de RustSec que
  font `cargo deny` et `cargo audit` ;
- le champ **Environment variables**, la liste des domaines par défaut, les délais des commandes
  et le blocage du merge, repris de la documentation de Claude Code ;
- la durée du script là-bas, qui doit tenir en 5 minutes pour que son résultat soit gardé ;
- le clone de la session : entier ou non, avec `origin/main` ou non (`commits` en a besoin).

Le premier essai, dans une session cloud, tient en quatre commandes :

```sh
bash scripts/cloud/setup.sh --check
```

```sh
git rev-parse --is-shallow-repository origin/main
```

```sh
df -h /
```

```sh
schuss-jvm cargo xtask verify
```
