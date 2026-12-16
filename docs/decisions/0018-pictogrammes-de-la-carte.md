# 0018 : les pictogrammes, sur la carte et ailleurs

- Date : 17 décembre 2026
- Statut : accepté

## Contexte

Le couloir design a décliné l'identité (#29) : le logo, les icônes d'app et les pictogrammes. Le
style de carte (#30) dessinait la difficulté de chaque piste deux fois : par sa couleur, et par
son pictogramme le long du trait. L'utilisateur a regardé les rendus et tranché les 16 et
17 décembre 2026.

## Choix

**L'identité.**
- L'icône d'app est en Givre.
- Le mot « Schuss » du logo est en Archivo 800, largeur 75.

**Le dessin des pictogrammes.**
- Les premiers, des traits abstraits, ont été refusés : « il y en a plein qui sont
  incompréhensibles ».
- Un pictogramme dessine l'objet lui-même, vu de côté. On le reconnaît sans son nom à 24 px.
- Les lieux suivent les symboles des panneaux publics, sans copier un jeu existant.
- L'utilisateur a choisi chaque dessin sur des planches côte à côte, à 24, 32 et 48 px, en clair et
  en sombre.
- Un test refuse deux pictogrammes trop semblables à 24 et 16 px.

**Sur la carte.**
- La couleur de la piste dit sa difficulté. Les pictogrammes de difficulté n'y sont pas par
  défaut : ils sont dans la légende, la fiche piste et les listes.
- Une option d'accessibilité, désactivée par défaut, les montre aussi sur la carte, pour qui ne
  distingue pas les couleurs. Le style les garde pour cela dans une couche masquée, au nom fixe.
- Les lieux et les types de remontées ont leur pictogramme sur la carte : c'est le seul moyen de
  savoir tout de suite ce qu'est un lieu ou une remontée. Les pictogrammes de remontées arrivent
  en J1, et leur placement sera montré à l'utilisateur avant d'être figé.
- Aucun autre pictogramme sur la carte : un test du style le vérifie.

## Conséquences

- [`identite.md`](../identite.md) et le [cadrage](../cadrage.md) le disent.
- Le réglage d'accessibilité et son texte arrivent avec l'écran des réglages, en J1.
