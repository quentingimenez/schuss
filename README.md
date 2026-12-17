<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="design/dist/logo/schuss_givre_dark.svg">
    <img src="design/dist/logo/schuss_givre_light.svg" alt="Schuss" width="300">
  </picture>
</p>

<p align="center">
  <strong>La carte des pistes, le bon chemin et ta journée de ski, dans toutes les stations de France.</strong><br>
  Sur iPhone, Android et le web. Même sans réseau.
</p>

<p align="center">
  <a href="https://github.com/quentingimenez/schuss/actions/workflows/rust.yml"><img alt="Rust" src="https://github.com/quentingimenez/schuss/actions/workflows/rust.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/quentingimenez/schuss/actions/workflows/web.yml"><img alt="Web" src="https://github.com/quentingimenez/schuss/actions/workflows/web.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/quentingimenez/schuss/actions/workflows/ffi.yml"><img alt="FFI" src="https://github.com/quentingimenez/schuss/actions/workflows/ffi.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/quentingimenez/schuss/actions/workflows/design.yml"><img alt="Design" src="https://github.com/quentingimenez/schuss/actions/workflows/design.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/quentingimenez/schuss/actions/workflows/nightly.yml"><img alt="Nightly" src="https://github.com/quentingimenez/schuss/actions/workflows/nightly.yml/badge.svg"></a>
  <br>
  <a href="#licences"><img alt="Code : MIT ou Apache-2.0" src="https://img.shields.io/badge/code-MIT%20%7C%20Apache--2.0-2f6f8f"></a>
  <a href="docs/donnees.md"><img alt="Données : ODbL" src="https://img.shields.io/badge/donn%C3%A9es-ODbL-2f6f8f"></a>
  <a href="https://github.com/quentingimenez/schuss/milestone/1"><img alt="Avancement du jalon 0" src="https://img.shields.io/github/milestones/progress-percent/quentingimenez/schuss/1?label=jalon%200"></a>
</p>

<p align="center">
  <a href="#ce-que-fait-schuss">Fonctionnalités</a> ·
  <a href="#où-en-est-le-projet">Avancement</a> ·
  <a href="#comment-cest-construit">Architecture</a> ·
  <a href="#contribuer">Contribuer</a> ·
  <a href="#documents">Documents</a>
</p>

> [!NOTE]
> Schuss est en construction : il n'y a encore rien à installer. Le jalon 0 pose les fondations et
> lève les risques techniques. La station de test est Val Cenis, en Savoie.

## Ce que fait Schuss

- **La carte** : les pistes par difficulté, les remontées par type et les lieux utiles : restaurants, refuges, secours, caisses… Une station se télécharge avant de partir et s'affiche sans réseau.
- **Les itinéraires** : d'un point à un autre du domaine, à ton niveau, sans les remontées que tu veux éviter. Le guidage se fait pas à pas, à la voix.
- **Le suivi** : ta position et ta journée, enregistrée écran verrouillé. Tes descentes reconnues, tes stats, l'import et l'export GPX.
- **La sécurité** : un écran SOS avec le 112, ta position et le poste de secours le plus proche. Le risque d'avalanche, et une alerte avant d'entrer dans une zone sans réseau.
- **Entre amis** : un groupe par code d'invitation et vos positions sur la carte, même sans réseau, de téléphone à téléphone en Bluetooth.

Le détail, jalon par jalon, est dans le [cadrage](docs/cadrage.md#fonctionnalités-par-jalon).

| Appareil | Technologie | Installation |
|---|---|---|
| iPhone | SwiftUI, MapLibre Native | Avec [SideStore](https://sidestore.io), sans l'App Store |
| Android | Kotlin, Jetpack Compose, MapLibre Native | Un APK, dans les releases GitHub |
| Web | React, MapLibre GL JS | Dans le navigateur, et installable comme une app |

## Où en est le projet

| Jalon | Contenu | Tickets fermés |
|---|---|---|
| [J0](docs/roadmap.md#j0--fondations-et-essais-des-risques) | Fondations et essais des risques | <img alt="Jalon 0" src="https://img.shields.io/github/milestones/progress/quentingimenez/schuss/1?label="> |
| [J1](docs/roadmap.md#j1--la-carte) | La carte | <img alt="Jalon 1" src="https://img.shields.io/github/milestones/progress/quentingimenez/schuss/2?label="> |
| [J2](docs/roadmap.md#j2--le-suivi) | Le suivi | <img alt="Jalon 2" src="https://img.shields.io/github/milestones/progress/quentingimenez/schuss/3?label="> |
| [J3](docs/roadmap.md#j3--les-itinéraires) | Les itinéraires | <img alt="Jalon 3" src="https://img.shields.io/github/milestones/progress/quentingimenez/schuss/4?label="> |
| [J4](docs/roadmap.md#j4--les-conditions-et-la-sécurité) | Les conditions et la sécurité | <img alt="Jalon 4" src="https://img.shields.io/github/milestones/progress/quentingimenez/schuss/5?label="> |
| [J5](docs/roadmap.md#j5--entre-amis) | Entre amis | <img alt="Jalon 5" src="https://img.shields.io/github/milestones/progress/quentingimenez/schuss/6?label="> |

Chaque jalon a ses critères de sortie dans la [feuille de route](docs/roadmap.md). Les tâches en
cours sont dans les [tickets](https://github.com/quentingimenez/schuss/issues).

## Comment c'est construit

La logique est écrite une seule fois, dans un cœur en Rust : lire une station, mesurer quelles
pistes sont reliées, puis découper les traces et calculer les itinéraires. Il ne lit ni fichier
ni réseau, et se teste vite, sous Linux. Les trois apps l'appellent et ne gardent que
l'interface.

```mermaid
flowchart LR
  osm["OpenSkiMap<br>OpenStreetMap"] --> pipeline["pipeline<br>Rust"]
  pipeline --> bundle[("paquet d'une station<br>JSON, ODbL")]
  bundle --> core["cœur<br>Rust, no_std"]
  core --> ffi["ffi<br>UniFFI"]
  core --> wasm["wasm<br>wasm-bindgen"]
  subgraph apps["Les apps"]
    ios["iPhone<br>SwiftUI"]
    android["Android<br>Compose"]
    web["Web<br>React"]
  end
  ffi --> ios
  ffi --> android
  wasm --> web
  identity["identité<br>jetons, icônes"] -.-> apps
  mapstyle["style de carte<br>MapLibre"] -.-> apps
```

| Dossier | Contenu |
|---|---|
| [`core/`](core/) | Le cœur, en Rust pur |
| [`ffi/`](ffi/), [`wasm/`](wasm/) | Le cœur vu de Swift, de Kotlin et du web |
| [`pipeline/`](pipeline/) | D'OpenSkiMap au paquet d'une station |
| [`ios/`](ios/), [`android/`](android/), [`web/`](web/) | Les trois apps |
| [`design/`](design/), [`style/`](style/) | L'identité (jetons, logo, icônes, pictogrammes) et le style de la carte |
| [`contracts/`](contracts/), [`fixtures/`](fixtures/), [`strings/`](strings/) | Les contrats entre les parties, la station de référence et les textes de l'app |
| [`xtask/`](xtask/) | `cargo xtask verify`, qui rejoue toute la CI |
| [`docs/`](docs/) | Le cadrage, l'architecture et les décisions |

## Une rigueur de test à part

Chaque changement passe les mêmes portes avant `main` :

1. **Les tests d'abord** : ils sont écrits à partir de la spec et vus en échec avant le code.
2. **Le sabotage** : on casse exprès le produit, et le test doit échouer.
3. **La mutation** : cargo-mutants, Stryker, Pitest et Muter modifient le code changé. Chaque
   mutant survivant est tué par un test ou justifié.
4. **Une revue indépendante**, qui cherche les tests qui ne peuvent pas échouer.
5. **`ci-gate`** : la CI de GitHub, sur une branche à jour avec `main`.

Les propriétés, le fuzz des lecteurs et les fixtures dorées complètent le tout. La méthode
complète est dans [docs/verification.md](docs/verification.md).

## Contribuer

Lis d'abord [CLAUDE.md](CLAUDE.md) : ses règles valent pour les humains comme pour les agents.
En bref :

- Une tâche part d'un ticket, sur une branche courte `<type>/<slug>`.
- Chaque partie du dépôt a un seul propriétaire, et les contrats ne changent que par une
  [décision](docs/decisions/).
- Les commits suivent [Conventional Commits](https://www.conventionalcommits.org/fr/), en anglais.
- Tout se vérifie dans le devcontainer de [`.devcontainer/`](.devcontainer/), le même que la CI :

```sh
cargo xtask verify             # rejoue la CI, étape par étape
cargo xtask verify --mutants   # et ajoute la mutation du code changé
```

## Documents

| Sujet | Document |
|---|---|
| Vision, contraintes et fonctionnalités | [Cadrage](docs/cadrage.md) |
| Le monorepo et la raison de chaque choix | [Architecture](docs/architecture.md) |
| Les jalons J0 à J5 et leurs critères de sortie | [Feuille de route](docs/roadmap.md) |
| Sources, licences et attribution | [Données](docs/donnees.md) |
| Thèmes, couleurs, polices et pictogrammes | [Identité visuelle](docs/identite.md) |
| Agents, collaboration GitHub et CI | [Organisation](docs/agents.md) |
| La rigueur de test | [Vérification](docs/verification.md) |
| Les choix faits depuis le cadrage | [Décisions](docs/decisions/) |

## Licences

Les données de la carte viennent d'OpenStreetMap et d'OpenSkiMap :
© OpenStreetMap contributors, OpenSkiMap. Elles sont sous
[ODbL](https://opendatacommons.org/licenses/odbl/), comme les paquets de station qui en dérivent.
Le détail est dans [docs/donnees.md](docs/donnees.md).

Le code est sous double licence, au choix : MIT ([LICENSE-MIT](LICENSE-MIT)) ou Apache-2.0
([LICENSE-APACHE](LICENSE-APACHE)) ([décision](docs/decisions/0002-licence-du-code.md)). Les
polices gardent leur licence d'origine ([design](design/README.md)).

> [!WARNING]
> Schuss est une aide. Sur place, les panneaux, les pisteurs et la fermeture des pistes passent
> toujours avant l'app.
