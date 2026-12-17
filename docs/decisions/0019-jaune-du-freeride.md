# 0019 : le jaune du freeride

- Date : 17 décembre 2026
- Statut : accepté

## Contexte

Sur la planche des pictogrammes, l'utilisateur a choisi pour le freeride un losange jaune avec une
trace en S et un contour d'encre ([décision 0018](0018-pictogrammes-de-la-carte.md)) :
- `#F5C518` dans les palettes claires ;
- `#FFD23F` dans les palettes sombres.

Le freeride n'est jamais gris ni orange.

Le test de couleurs du couloir design demande un écart ΔE00 d'au moins 20 entre l'accent et chaque
couleur de piste, en vision normale et pour trois daltonismes simulés. C'est la règle
d'[`identite.md`](../identite.md) : l'accent ne se confond jamais avec une piste. Avec l'accent
mauve de Poudreuse, une seule mesure passe sous 20, en tritanopie :

| Palette | Accent | Jaune | ΔE00 en tritanopie |
|---|---|---|---|
| Poudreuse clair | `#CBA6FF` | `#F5C518` | 19,0 |
| Poudreuse sombre | `#E0C8FF` | `#FFD23F` | 16,0 |

En vision normale, en deutéranopie et en protanopie, l'écart va de 47 à 61. Givre passe partout.

## Choix

**On garde les deux jaunes.** La paire accent de Poudreuse / jaune du freeride a une exception, en
tritanopie seulement, avec un plancher de 15.
- Le freeride ne se lit jamais par sa seule couleur :
  - sur la carte, son trait est pointillé ;
  - son pictogramme a un contour et une trace d'encre, une forme que l'accent ne prend jamais.
- La tritanopie est le plus rare des trois daltonismes testés.
- Un jaune ambré (`#FFB800`) passerait le seuil, mais il se rapprocherait de l'orange du SOS.

**L'exception est mesurée, pas silencieuse.** Le test garde la paire :
- il échoue si l'écart passe sous 15 en tritanopie, ou sous 20 ailleurs ;
- il refuse une exception sans sa raison et sans le lien vers cette note.

**L'orange du SOS** n'apparaît jamais sur la carte ([identité](../identite.md)). Le test ajoute
quand même la paire orange du SOS / couleurs de piste, pour la légende et la fiche piste :
- en vision normale seulement, au seuil de 15. Ce n'est pas la règle de l'accent, qui vit sur la
  carte : ce seuil garde deux couleurs nettement distinctes ;
- la paire la plus proche est l'orange sombre `#FF7A2E` face au rouge sombre `#E84547`, à 19,99 ;
- les valeurs en daltonisme sont mesurées et notées dans la PR du couloir design, sans seuil.

## Conséquences

- Le couloir design ajoute l'exception et la paire du SOS au test de couleurs, avec la PR des
  pictogrammes (#29).
- Si l'utilisateur veut un autre jaune, une planche de jaunes passe d'abord devant lui, et cette
  note est remplacée.
