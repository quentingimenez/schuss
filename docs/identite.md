# Identité visuelle : le brief

L'identité se fait avant les écrans du jalon 1, qui en dépendent. Elle peut avancer pendant les
essais techniques du jalon 0. Ce document est le brief ; il deviendra le guide d'identité
(principes, ce qu'il faut faire et ne pas faire, ton des textes) une fois la direction choisie.

## Contraintes propres au ski

- **Plein soleil sur la neige** : contrastes au moins WCAG AA partout, et AAA pour les noms sur
  la carte et les chiffres clés. Textes grands.
- **Gants** : des zones tactiles d'au moins 56 pt sur les commandes du suivi et de l'écran SOS.
- **Couleurs de difficulté réservées** : vert, bleu, rouge et noir (norme française), et le
  jaune du freeride, ne servent qu'aux pistes. La couleur d'accent de la marque ne doit jamais
  s'y confondre, y compris pour une personne daltonienne. Une seule exception, mesurée : l'accent
  de Poudreuse face au jaune du freeride en tritanopie, avec un plancher de 15 au lieu de 20
  ([décision 0019](decisions/0019-jaune-du-freeride.md)).
- **Daltonisme** : la difficulté se lit aussi sans la couleur (pictogramme ou motif en plus).
  Sur la carte, la couleur porte la difficulté : ses pictogrammes sont dans la légende, la fiche
  piste et les listes, et une option d'accessibilité, désactivée par défaut, les montre aussi sur
  la carte ([décision 0018](decisions/0018-pictogrammes-de-la-carte.md)).
- **Thème de l'appareil** : l'app, la carte et le web suivent le réglage clair ou sombre du
  système (`prefers-color-scheme` sur le web, l'apparence système sur iOS et Android). Si
  l'appareil ne donne pas de réglage, c'est le thème clair. Les deux thèmes sont conçus avec le
  même soin : le clair pour le plein soleil, le sombre aussi pour la batterie des écrans OLED.
  Le test de contraste vérifie les deux.
- **Polices sous licence libre (OFL)**, à intégrer dans les trois apps, avec des chiffres
  tabulaires pour les stats.
- **Rien de copié** : ni plan des pistes officiel, ni logo de station, ni affiche existante.

## Inspirations : l'accueil de Gondle

On en garde l'esprit :
- **Ton** : tutoiement, questions courtes et chaleureuses (« Où vas-tu skier ? »), un niveau dit
  en mots, de « Tranquille » à « Tout est permis ».
- **Fond et cartes** : fond gris très clair, cartes blanches très arrondies.
- **Typographie** : titres très gras à l'espacement serré, texte courant sobre, chiffres en
  direct en police mono.
- **Couleur** : un seul accent vif, réservé aux états (coché, ouvert, sélectionné).
- **Commandes** : bouton principal noir en pilule, avec en dessous un lien discret
  (« Pas maintenant »).
- **Illustrations** : motifs de courbes de niveau, ligne pointillée de l'itinéraire.
- **Carte** : relief gris ombré avec courbes de niveau, pistes en traits de couleur fins,
  remontées noires avec un point à chaque gare, lieux en pastilles, noms le long des lignes ;
  bandeau de guidage noir, boussole, bascule 2D/3D.

On ne copie pas leur couleur d'accent, leur logo, leurs illustrations ni leurs écrans à
l'identique. L'identité de Schuss reste la sienne.

## La démarche

1. **Une planche de trois variantes dans cet esprit** : [`design/directions.html`](../design/directions.html).
   Elles diffèrent par la couleur d'accent (distincte des couleurs de piste), le couple de
   polices (titres et chiffres mono) et le traitement des illustrations et du fond de carte.
   Chacune montre :
   - un logo esquissé et une icône d'app ;
   - une palette, en clair et en sombre ;
   - trois écrans types : une question de l'accueil, la carte, le suivi.

   La page calcule elle-même ses contrastes et l'écart entre l'accent et les couleurs de piste,
   en vision normale et en daltonisme simulé.

   Les trois directions, sur la même station inventée (Pralouvet 1850) :

   | Direction | Idée | Accent (clair / sombre) | Polices (titres + chiffres) | Carte |
   |---|---|---|---|---|
   | Givre | Des traits fins comme le givre sur une vitre | turquoise `#00D2BA` / `#4DF5E2` | Archivo + B612 Mono | gravée : hachures fines, courbes tous les 25 m |
   | Heure rose | Le moment où les sommets rosissent | rose `#FF85C0` / `#FFB3DA` | Bricolage Grotesque + Martian Mono | en paliers : un aplat par tranche de 150 m |
   | Poudreuse | La neige fraîche vue de près | mauve `#CBA6FF` / `#E0C8FF` | M PLUS Rounded 1c + Atkinson Hyperlegible Mono | tramée : ombres en points, courbes pointillées |

   Ce qui est commun aux trois :
   - les couleurs de piste ;
   - les pictogrammes de difficulté : rond, carré, triangle, losange ;
   - l'orange secours, réservé au SOS et jamais utilisé sur la carte.

   Les polices viennent de Google Fonts : ouvre la planche par un serveur local (configuration
   `design-board` de `.claude/launch.json`), pas comme un fichier, sinon elles ne se chargent
   pas.
2. Tu choisis une direction, ou tu en mélanges plusieurs. **Choix du 15 décembre 2026**
   ([décision 0001](decisions/0001-identite-deux-themes.md)) :
   - deux thèmes de marque, **Givre** par défaut et **Poudreuse**, chacun en clair et en sombre ;
   - le logo de Poudreuse et la police de texte de Givre (Archivo), pour les deux thèmes ;
   - les chiffres en Atkinson Hyperlegible Mono, dans une police propre à Schuss dont le 8 a
     deux boucles de même hauteur (variante A2 de la [comparaison](../design/chiffres.html)) ;
   - d'un thème à l'autre ne changent que l'accent et le traitement des illustrations et de la
     carte.
3. Le couloir design la décline :
   - le logo : version complète, monogramme et monochrome, en SVG ;
   - la palette et la typographie ;
   - les pictogrammes : types de remontées, lieux, difficulté ;
   - des maquettes des écrans clés : le parcours d'accueil, la carte, la fiche piste, le suivi ;
   - le style de carte MapLibre (`style/` et ses sprites) ;
   - le ton des textes (en français, simple et direct).

   **Choix du 16 décembre 2026** ([décision 0018](decisions/0018-pictogrammes-de-la-carte.md)),
   faits sur des planches rendues côte à côte :
   - l'icône d'app en Givre, et le mot « Schuss » du logo en Archivo 800, largeur 75 ;
   - des pictogrammes qui dessinent l'objet lui-même, vu de côté, reconnaissables sans leur nom à
     24 px ; les premiers, trop abstraits, ont été refusés ;
   - sur la carte, seuls les lieux et les types de remontées ont un pictogramme.

## Livrables dans le dépôt

- `design/tokens.json` : la source unique des couleurs, polices, tailles et espacements. Elle
  génère les variables CSS pour le web, `SchussTokens.swift` et `SchussTokens.kt` (avec Style
  Dictionary), dans `design/dist/`.
- `design/` : le logo, les pictogrammes et les sources des icônes.
- Les icônes d'app :
  - iOS : 1024 px, en versions claire, sombre et teintée ;
  - Android : icône adaptative avec sa version monochrome ;
  - le favicon et les icônes PWA ;
  - l'icône de la source SideStore et l'aperçu GitHub.
- Ce document, complété par la direction choisie.
- Un **test de contraste** dans `verify` : il échoue dès qu'une paire texte/fond, ou une couleur
  de piste sur le fond de carte, passe sous le seuil, dans un thème ou dans l'autre.

## Le ton des textes

- Tutoiement, phrases courtes, verbes d'action (« Choisis ta station », « Pas maintenant »).
- Chaleureux sans être familier ; jamais de jargon technique.
- La sécurité est dite simplement : « Schuss est une aide ; si les panneaux sur place disent
  autre chose, suis les panneaux. »
- Tous les textes vivent dans `strings/fr.json`, le même pour les trois apps.
