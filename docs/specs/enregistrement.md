# Spec : l'enregistrement des positions au jalon 0

Jalon 0, couloirs android et ios (tickets #32 et #33). Pas de contrat du cœur : au jalon 0,
cette logique vit dans `android/core` et dans `ios/SchussKit`, la même des deux côtés. Le suivi
du jalon 2 la reprendra dans le cœur Rust.

## But

Lever les risques du jalon 0 ([feuille de route](../roadmap.md)) :
- sur l'iPhone, 30 minutes d'enregistrement écran verrouillé, sans trou de plus de 10 s ;
- sur l'émulateur Android, un service de premier plan qui enregistre une trace injectée, écran
  éteint ;
- un baromètre qui donne des valeurs.

L'app doit donc enregistrer des positions, les garder sur le téléphone, et montrer de quoi juger
l'essai : le nombre de points, la durée et le plus long trou.

## Un point

| Champ | Type | Sens |
|---|---|---|
| `time` | entier, millisecondes depuis le 1er janvier 1970 UTC | L'heure de la mesure, donnée par le système de position, pas l'heure de réception |
| `latitude`, `longitude` | double, degrés WGS 84 | La position |
| `altitude` | double, mètres, ou absent | L'altitude du système de position ; une valeur non finie compte comme absente |
| `accuracy` | double, mètres, ou absent | La précision horizontale : le rayon que donne le système |

## Le filtre

Les points se traitent dans l'ordre où ils arrivent. Un point est **gardé** quand il passe les
quatre règles, dans cet ordre ; sinon il est **rejeté**, pour la première règle qu'il enfreint.

| Règle | Un point est gardé quand | Rejet |
|---|---|---|
| 1 | `latitude` et `longitude` sont finies, de -90 à 90 et de -180 à 180, bornes comprises | `invalid_position` |
| 2 | `accuracy` est présente, finie, de 0 à 50 m, bornes comprises | `inaccurate` |
| 3 | `time` est strictement après celui du dernier point gardé | `not_after` |
| 4 | la distance au dernier point gardé ne dépasse pas 60 m par seconde écoulée | `too_fast` |

- Le premier point d'un enregistrement ne passe que les règles 1 et 2.
- Un point rejeté ne change rien : ni les fichiers, ni le résumé, ni le « dernier point gardé ».
- Règle 4 : le point est gardé quand `distance × 1000 ≤ 60 × (time − time du dernier gardé)`,
  la distance en mètres et les heures en millisecondes. 60 m en 1 000 ms est gardé ; 60,001 m en
  1 000 ms est rejeté.
- La distance est celle du grand cercle, par la formule de haversine, sur une sphère de rayon
  6 371 008,8 m :
  `d = 2R · asin(√(sin²(Δφ/2) + cos φ1 · cos φ2 · sin²(Δλ/2)))`, les angles en radians.

Les seuils : au-delà de 50 m, un point peut tomber sur une autre piste. 60 m/s font 216 km/h,
plus qu'un skieur ou une remontée sur un domaine : au-dessus, c'est un saut du GPS. Après un
saut, les points suivants sont comparés au dernier point gardé ; la vitesse apparente baisse avec
le temps, et l'enregistrement reprend tout seul.

Des distances de référence, au millimètre :

| De (`latitude`, `longitude`) | À | Distance |
|---|---|---|
| 45, 6 | 45, 6 | 0 m |
| 45, 6 | 45,001, 6 | 111,195 m |
| 0, 0 | 0, 0,001 | 111,195 m |
| 45, 6 | 45, 6,001 | 78,627 m |
| 45,2, 6,7 | 45,21, 6,72 | 1 921,356 m |
| 0, 179,9995 | 0, -179,9995 | 111,195 m |
| 90, 0 | -90, 0 | 20 015 114,442 m |

## Les fichiers

- Un **enregistrement** commence quand l'utilisateur le démarre et finit quand il l'arrête.
- Chaque point gardé est écrit à la fin du fichier en cours, une ligne par point, terminée par
  un saut de ligne, et confié au disque avant le point suivant. Un arrêt brutal perd au plus le
  point en cours d'écriture.
- Un fichier contient 600 points au plus : 10 minutes à un point par seconde. Le 601e point
  gardé ouvre un nouveau fichier. Un fichier fermé n'est plus jamais ouvert en écriture : un
  fichier abîmé coûte 10 minutes au plus.
- Le nom d'un fichier : `<début>-<numéro>`, puis l'extension du couloir. `<début>` est l'heure
  du début de l'enregistrement, en UTC, `20261224T093000Z` ; `<numéro>` part de `0001`, sur
  quatre chiffres au moins.
- Relire un fichier redonne exactement ses points : les mêmes entiers, les mêmes doubles, et une
  altitude absente reste absente. Une dernière ligne coupée (sans saut de ligne, ou illisible)
  est ignorée, et tous les points d'avant sont rendus.
- Démarrer un nouvel enregistrement ne touche à aucun fichier d'un enregistrement passé.
- Les fichiers restent dans le stockage privé de l'app, hors de toute sauvegarde : une trace est
  une donnée personnelle, elle ne quitte pas le téléphone.

Le format de la ligne est propre à chaque app au jalon 0 : aucun fichier ne passe d'une app à
l'autre. Le jalon 2 le remplace par le journal du cœur.

## Le résumé

L'app le tient à jour à chaque point gardé, et le retrouve en relisant les fichiers d'un
enregistrement : les deux donnent le même.

| Valeur | Sens | Texte |
|---|---|---|
| points | Le nombre de points gardés | `tracking.points` |
| durée | Du premier au dernier point gardé, en minutes entières, arrondie vers le bas | `tracking.duration` |
| trou | Le plus long écart entre deux points gardés qui se suivent, en secondes entières, arrondi vers le haut ; 0 avec moins de deux points | `tracking.gap` |

Les frontières : un écart de 10 000 ms donne 10, et 10 001 ms donne 11 ; 59 999 ms de durée
donnent 0, et 60 000 ms donnent 1. L'essai de 30 minutes est réussi quand la durée vaut 30 au
moins et le trou 10 au plus.

## Le baromètre

- Une mesure : une pression en hectopascals. Android la donne en hPa ; CMAltimeter la donne en
  kilopascals, que SchussKit multiplie par 10.
- Une mesure est valide quand elle est finie, de 300 à 1 100 hPa, bornes comprises. Une mesure
  non valide est ignorée : elle ne change pas l'état.
- Trois états : **absent** (l'appareil n'a pas de baromètre), **en attente** (il en a un, sans
  mesure valide encore) et **mesuré**, avec la dernière mesure valide.
- La valeur affichée est en hPa entiers, arrondie au plus proche, la moitié vers le haut :
  1 013,5 donne 1 014, et 1 013,49 donne 1 013.
- Sans baromètre, l'app le dit (`barometer.unavailable`) et l'enregistrement marche quand même.
- Au jalon 0, la pression n'entre pas dans les fichiers : le dénivelé vient au jalon 2.

## L'écran

Sur la carte, un panneau en bas de l'écran :
- le bouton de l'enregistrement : `tracking.start`, puis `tracking.stop` ;
- pendant l'enregistrement, `tracking.recording` ;
- le résumé de l'enregistrement en cours, ou du dernier : trois lignes, le texte à gauche et le
  nombre à droite ;
- le baromètre : `barometer.pressure` et sa valeur, ou `barometer.unavailable` ;
- sur iOS seulement, le bouton `health.request` (ticket #33).

La position :
- Android explique l'autorisation avant de la demander : `permission.location.reason` et le
  bouton `permission.location.allow`, puis la demande du système. iOS porte
  `permission.location.reason` dans la demande du système elle-même.
- Sans autorisation, `permission.location.denied` prend la place du résumé. La carte reste, et
  l'app ne plante pas.
- Sur Android, la notification du service a pour titre `tracking.notification.title`, dans le
  canal `tracking.notification.channel`.

Chaque bouton fait 56 pt de côté au moins ([vérification](../verification.md)). Les textes
viennent de `strings/fr.json`, les couleurs des jetons.

## Ce qui ne doit rien changer

- Aucune requête réseau pendant un enregistrement.
- Un point rejeté ne change ni les fichiers ni le résumé.
- Arrêter puis redémarrer ne réécrit aucun fichier.
- Une mesure de pression non valide ne change pas l'état du baromètre.

## Les critères d'acceptation

Les mêmes sur Android et sur iOS :
- chaque règle du filtre, avec ses frontières exactes : 90 et -90, 180 et -180, une précision de
  0 et de 50 m, une heure égale à celle du dernier point gardé, 60 m en 1 000 ms ;
- chaque distance de référence, au millimètre ;
- le 600e et le 601e point, le nom des fichiers, la relecture, la dernière ligne coupée ;
- chaque frontière du résumé et du baromètre ;
- des propriétés : un point gardé est toujours après le précédent ; relire ce qu'on a écrit
  redonne les mêmes points ; le résumé tenu à jour égale le résumé relu.

Android : sur l'émulateur, le service de premier plan enregistre une trace injectée, écran
éteint, et l'app ne fait aucune requête réseau. iOS : le mode d'arrière-plan de la position est
déclaré, et l'enregistrement continue écran verrouillé ; l'essai de 30 minutes se fait sur
l'iPhone de l'utilisateur.

## Pas au jalon 0

Le lissage, le découpage en montées et descentes, les stats, la reconnaissance des pistes,
l'altitude du baromètre, l'import et l'export GPX : jalon 2, dans le cœur.
