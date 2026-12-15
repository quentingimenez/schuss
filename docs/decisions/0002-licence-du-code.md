# 0002 : licence du code MIT/Apache-2.0

- Date : 15 décembre 2026
- Statut : accepté

## Contexte

Le dépôt est public. Il fallait une licence pour le code ; les données suivent déjà l'ODbL
d'OpenStreetMap ([données](../donnees.md)).

## Choix

- Le code est sous double licence **MIT ou Apache-2.0**, au choix de l'utilisateur du code.
- Les paquets de station, bases de données dérivées d'OpenStreetMap et d'OpenSkiMap, restent
  sous **ODbL**.
- Les polices gardent leur licence d'origine (SIL Open Font License 1.1).

## Raison

C'est la double licence courante dans l'écosystème Rust. Elle est très permissive, et la partie
Apache-2.0 ajoute une clause sur les brevets.

## Conséquences

- Les fichiers `LICENSE-MIT` et `LICENSE-APACHE` sont ajoutés à la racine à la vague 0 du
  jalon 0, avec le texte officiel de chaque licence.
- Les crates Rust déclarent `license = "MIT OR Apache-2.0"`, et `cargo deny` vérifie que les
  dépendances restent compatibles.
