# 0001 : deux thèmes de marque, Givre par défaut et Poudreuse

- Date : 15 décembre 2026
- Statut : accepté

## Contexte

La planche [`design/directions.html`](../../design/directions.html) proposait trois directions
d'identité : Givre, Heure rose et Poudreuse ([brief](../identite.md)).

## Choix

- L'app propose **deux thèmes de marque** : **Givre**, le thème par défaut, et **Poudreuse**.
  Chacun existe en clair et en sombre et suit le réglage de l'appareil.
- **Le logo** est celui de Poudreuse, pour les deux thèmes.
- **La police du texte** (titres et texte courant) est celle de Givre, Archivo, pour les deux
  thèmes.
- **Les chiffres** : Atkinson Hyperlegible Mono, la police des chiffres de Poudreuse, pour les
  deux thèmes. L'utilisateur l'a choisie sur la comparaison
  [`design/chiffres.html`](../../design/chiffres.html), plutôt que B612 Mono avec les « 0 »,
  « 3 » et « 4 » d'Atkinson. Une retouche est demandée : le 8 d'Atkinson a une boucle du haut
  plus petite que celle du bas, et il doit être mieux équilibré. Parmi quatre variantes (en haut
  de la même page), l'utilisateur a choisi **A2, le 8 d'Atkinson rééquilibré** :
  - les deux boucles ont la même hauteur (0,347 em), au lieu de 0,326 et 0,368 em ;
  - la boucle du haut fait 90 % de la largeur de celle du bas, au lieu de 71 % ;
  - pour cela, le trait du milieu descend de 0,021 em et la partie haute s'élargit ; les flancs
    du haut prennent l'épaisseur des autres chiffres (0,125 em au lieu de 0,103 em), et les
    traits horizontaux ne changent pas ;
  - la chasse reste celle d'Atkinson (0,632 em), donc l'alignement tabulaire tient.

  L'ébauche de la planche a été faite par un script sans dépendance. Le vrai glyphe sera
  reconstruit par le script fontTools de la police (voir les conséquences).
- Ce qui change d'un thème à l'autre : la couleur d'accent et le traitement des illustrations et
  de la carte (gravée pour Givre, tramée pour Poudreuse).
- Ce qui ne change pas : les couleurs de piste et leurs pictogrammes, l'orange secours du SOS, le
  logo, les polices, le ton des textes.

## Raison

C'est le choix de l'utilisateur après avoir comparé les trois directions sur la planche.

## Conséquences

- `design/tokens.json` porte quatre palettes : deux thèmes × clair et sombre. Le test de contraste
  et le test d'écart entre l'accent et les pistes couvrent les quatre.
- Le style de carte (`style/`) existe en deux traitements, chacun en clair et en sombre.
- Les réglages de l'app permettent de choisir le thème (J1), Givre par défaut.
- Les captures d'écran de la CI couvrent les deux thèmes, en clair et en sombre.
- Schuss livre **sa propre police de chiffres**, dérivée d'Atkinson Hyperlegible Mono avec le 8
  retouché. Les deux polices en jeu sont sous OFL 1.1, et aucune ne déclare de nom réservé
  (`OFL.txt` et `METADATA.pb` du dépôt google/fonts). Un nouveau nom reste conseillé.
  - Elle est construite par un script reproductible dans `design/` (fontTools), jamais à la
    main, et la CI vérifie que le fichier livré correspond au script.
  - Elle garde l'OFL et les copyrights d'origine.
  - Elle ajoute l'espace fine insécable (U+202F) du format français (« 2 860 m ») et le prime
    (U+2032) des coordonnées, absents d'Atkinson.
  - Le même fichier sert à iOS, à Android et au web.
  - Un test vérifie que les dix chiffres gardent la même chasse (alignement tabulaire).
