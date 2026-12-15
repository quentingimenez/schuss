# Schuss

Une app pour skier en France : la carte des domaines skiables, des itinéraires dans le domaine
et le suivi de ta journée.

- **La carte** : les pistes par difficulté, les remontées mécaniques et les lieux utiles
  (restaurants, refuges, secours, caisses…), même hors-ligne.
- **Les itinéraires** : d'un point à un autre du domaine, à ton niveau, guidés pas à pas.
- **Le suivi** : ta position, l'enregistrement de ta journée, l'import GPX et, plus tard, tes
  amis sur la carte.

Schuss existe sur iPhone (SwiftUI, installé avec SideStore), sur Android (Kotlin/Compose, APK) et
sur le web.

## État

Le cadrage est terminé ; le code n'a pas commencé. Le jalon 0 (fondations et essais des risques)
est le prochain. Voir la [feuille de route](docs/roadmap.md).

## Documents

- [Cadrage](docs/cadrage.md) : vision, contraintes vérifiées, fonctionnalités par jalon.
- [Architecture](docs/architecture.md) : le monorepo et les raisons de chaque choix.
- [Feuille de route](docs/roadmap.md) : les jalons J0 à J5 et leurs critères de sortie.
- [Données](docs/donnees.md) : sources, licences, attribution.
- [Identité visuelle](docs/identite.md) : le brief.
- [Organisation](docs/agents.md) : agents, collaboration GitHub, CI.
- [Vérification](docs/verification.md) : la rigueur de test.

Pour contribuer, lis d'abord [CLAUDE.md](CLAUDE.md) : ces règles valent pour les humains comme
pour les agents.

## Données et licences

Les données de la carte viennent d'OpenStreetMap et d'OpenSkiMap :
© OpenStreetMap contributors, OpenSkiMap. Elles sont sous
[ODbL](https://opendatacommons.org/licenses/odbl/), et les paquets de station dérivés le seront
aussi. Le détail est dans [docs/donnees.md](docs/donnees.md).

Le code est sous double licence MIT ([LICENSE-MIT](LICENSE-MIT)) ou Apache-2.0
([LICENSE-APACHE](LICENSE-APACHE)), au choix ([décision](docs/decisions/0002-licence-du-code.md)).
Les polices gardent leur licence d'origine ([design](design/README.md)).

## Avertissement

Schuss est une aide. Sur place, les panneaux, les pisteurs et la fermeture des pistes passent
toujours avant l'app.
