# Spec : l'enregistrement des positions au jalon 0

Jalon 0, couloirs android et ios (tickets #32 et #33). Pas de contrat du cœur : au jalon 0,
cette logique vit dans `android/core` et dans `ios/SchussKit`, la même des deux côtés. Elle est
écrite deux fois parce que le jalon 0 prouve chaque plateforme seule, avant que le cœur ne
sache suivre une journée. Le suivi du jalon 2 la reprendra dans le cœur Rust : le cœur, sans
I/O, décidera et encodera ; l'app écrira.

## But

Lever les risques du jalon 0 ([feuille de route](../roadmap.md)) :
- sur l'iPhone, 30 minutes d'enregistrement écran verrouillé, sans trou de plus de 10 s ;
- sur l'émulateur Android, un service de premier plan qui enregistre des positions injectées,
  écran éteint ;
- un baromètre qui donne des valeurs.

L'app doit donc enregistrer des positions, les garder sur le téléphone, et montrer de quoi juger
l'essai : le nombre de points, la durée, le plus long trou et le nombre de points rejetés.

## Un point

| Champ | Type | Sens |
|---|---|---|
| `time` | entier signé de 64 bits, millisecondes depuis le 1er janvier 1970 UTC | L'heure de la mesure, donnée par le système de position, pas l'heure de réception |
| `latitude`, `longitude` | double, degrés WGS 84 | La position |
| `altitude` | double, mètres, ou absent | La hauteur au-dessus de l'ellipsoïde WGS 84, pas du niveau de la mer ; une valeur non finie compte comme absente |
| `accuracy` | double, mètres, ou absent | La précision horizontale : le rayon que donne le système ; une valeur non finie compte comme absente |

### Du système au point

| Champ | Android (`android.location.Location`) | iOS (`CLLocation`) |
|---|---|---|
| `time` | `getTime()` | `floor(timestamp.timeIntervalSince1970 × 1000)` |
| `latitude`, `longitude` | `getLatitude()`, `getLongitude()` | `coordinate` |
| `altitude` | `getAltitude()` ; absente quand `hasAltitude()` est faux | `ellipsoidalAltitude` ; présente seulement quand `verticalAccuracy` est supérieure à 0 |
| `accuracy` | `getAccuracy()`, un `float` élargi en double sans arrondi ; absente quand `hasAccuracy()` est faux | `horizontalAccuracy` ; absente quand elle est négative |

- Sur iOS, une heure non finie, ou hors des bornes de la règle 1 une fois en millisecondes, donne
  un point rejeté `invalid_time` : la conversion ne plante jamais.
- Une `verticalAccuracy` qui n'est pas un nombre (NaN) n'est pas supérieure à 0 : l'altitude
  est absente. Une précision non finie donne un champ absent, sur les deux apps.
- Les points d'un même lot se traitent dans l'ordre du tableau que donne le système.
- Cette conversion est une fonction pure, testée comme le filtre. Elle reçoit les valeurs
  brutes (l'heure, les coordonnées, `hasAccuracy()`, `verticalAccuracy`…), pas l'objet du
  système : `android/core` et SchussKit sous Linux ne le voient pas.

## Le filtre

Un enregistrement a un **instant de début** : l'horloge de l'appareil quand il démarre
(à l'appui, ou quand l'autorisation arrive si l'appui a dû la demander : « L'écran »), en
millisecondes, dans les mêmes bornes que `time`. La logique le reçoit en paramètre.
Hors de ces bornes, l'enregistrement ne démarre pas : il n'a pas de nom de fichier
(« Les fichiers »), et l'app reste à l'arrêt. L'instant de début ne change jamais ensuite,
même quand le nom du fichier avance d'une seconde.

Les points se traitent dans l'ordre où ils arrivent. Un point est **gardé** quand il passe les
six règles, dans cet ordre ; sinon il est **rejeté**, pour la première règle qu'il enfreint.

| Règle | Un point est gardé quand | Rejet |
|---|---|---|
| 1 | `time` va de 0 à 253 402 300 799 999 (la fin de l'an 9999), bornes comprises | `invalid_time` |
| 2 | `latitude` et `longitude` sont finies, de -90 à 90 et de -180 à 180, bornes comprises | `invalid_position` |
| 3 | `accuracy` est présente, finie, de 0 à 50 m, bornes comprises | `inaccurate` |
| 4 | `time` n'est pas avant l'instant de début | `before_start` |
| 5 | `time` est strictement après celui du dernier point gardé | `not_after` |
| 6 | la distance au dernier point gardé ne dépasse pas 60 m par seconde écoulée | `too_fast` |

- Le premier point gardé d'un enregistrement ne passe que les règles 1 à 4.
- Un point rejeté ne change rien : ni les fichiers, ni le « dernier point gardé ». Il compte
  seulement dans les points rejetés du résumé.
- Un point à la latitude 91 et sans précision est rejeté `invalid_position` : la première règle
  enfreinte donne le rejet.
- Règle 3 : une précision de -0,0 vaut 0, elle est gardée.
- Règle 4 : le système peut donner d'abord une position ancienne, gardée en mémoire. Sans cette
  règle, elle créerait un faux trou.
- Règle 6 : le point est gardé quand `distance × 1000 ≤ 60 × Δ`. La distance est en mètres ; `Δ`
  est `time` moins celui du dernier point gardé, en millisecondes, converti en double.
- La distance est celle du grand cercle, par la formule de haversine, sur une sphère de rayon
  6 371 008,8 m :
  `d = 2R · asin(√(sin²(Δφ/2) + cos φ1 · cos φ2 · sin²(Δλ/2)))`, les angles en radians.
  La formule est appliquée telle quelle, sans borner ce que reçoit `asin`. Entre deux points
  presque aux antipodes, l'arrondi pourrait donner une distance qui n'est pas un nombre : le
  point est alors rejeté `too_fast`, sur les deux apps.

Les seuils : au-delà de 50 m, un point peut tomber sur une autre piste. 60 m/s font 216 km/h,
plus qu'un skieur ou une remontée sur un domaine : au-dessus, c'est un saut du GPS. Après un
saut, les points suivants sont comparés au dernier point gardé ; la vitesse apparente baisse avec
le temps, et l'enregistrement reprend tout seul.

### Les distances de référence

Une implémentation les retrouve à un millimètre près : `|d − référence| ≤ 0,001 m`.

| De `(latitude, longitude)` | À | Distance en mètres |
|---|---|---|
| `(45, 6)` | `(45, 6)` | 0 |
| `(45, 6)` | `(45.001, 6)` | 111,19508 |
| `(0, 0)` | `(0, 0.001)` | 111,19508 |
| `(45, 6)` | `(45, 6.001)` | 78,62680 |
| `(45.2, 6.7)` | `(45.21, 6.72)` | 1 921,35587 |
| `(0, 179.9995)` | `(0, -179.9995)` | 111,19508 |
| `(90, 0)` | `(-90, 0)` | 20 015 114,44204 |

### La frontière de la vitesse

Aucune paire de coordonnées ne donne 60 m exactement sur chaque plateforme : le dernier bit du
sinus change. La frontière se teste donc par le temps, à distance fixe. La marge est de 15 mm au
moins de chaque côté.

| Du dernier point gardé | Au point | Gardé à partir de `Δ` = | `too_fast` jusqu'à `Δ` = |
|---|---|---|---|
| `(45, 6)` | `(45.001, 6)` | 1 854 ms | 1 853 ms |
| `(45, 6)` | `(45, 6.001)` | 1 311 ms | 1 310 ms |
| `(45.2, 6.7)` | `(45.21, 6.72)` | 32 023 ms | 32 022 ms |

Au même endroit, la distance vaut 0 : le point est gardé dès `Δ` = 1 ms.

## L'enregistrement

- Un **enregistrement** commence quand l'utilisateur le démarre et finit quand il l'arrête.
- Il ne démarre qu'avec l'autorisation de la position exacte. Si elle est retirée en cours de
  route, il s'arrête comme si l'utilisateur l'arrêtait, et ne reprend pas seul si elle revient
  (« L'écran »).
- Si l'app est tuée ou plante, l'enregistrement est fini. Au lancement suivant, l'app est à
  l'arrêt et montre le résumé relu du dernier enregistrement.
- Si une écriture échoue (disque plein), l'enregistrement s'arrête. Le point ne compte ni dans
  les points ni dans les rejetés. `tracking.error.storage` prend la place de
  `tracking.recording` jusqu'au prochain démarrage.
- Un point donné à un enregistrement fini, arrêté par l'utilisateur ou par une écriture en
  échec, ne change rien : ni les fichiers, ni le résumé, rejetés compris.
- Le **dernier enregistrement**, celui dont l'écran montre le résumé une fois à l'arrêt : dans
  le même lancement de l'app, celui qui vient de finir, même sans point gardé ; après un
  nouveau lancement, celui des fichiers.

## Les fichiers

- Chaque point gardé est écrit à la fin du fichier en cours, une ligne par point, terminée par
  un saut de ligne (U+000A). La ligne est vidée vers le système avant le point suivant : un
  second lecteur du fichier la voit. Un arrêt brutal de l'app perd au plus le point en cours
  d'écriture.
- Le premier fichier naît avec le premier point gardé : un enregistrement sans point gardé ne
  laisse aucun fichier. Le dossier, lui, peut exister ou non avant ce premier point.
- Un fichier sans point ne reste pas. Le premier point d'un fichier est écrit quand sa ligne
  entière, saut de ligne compris, est écrite et vidée sans erreur. Si l'ouverture, l'écriture
  ou le vidage échoue avant, l'app supprime ce fichier qu'elle vient de créer, quels que
  soient ses octets, le premier comme un suivant. L'enregistrement s'arrête comme pour toute
  écriture qui échoue, que la suppression réussisse ou non. L'app ne supprime aucun autre
  fichier : ni un fichier qui existait déjà, ni un fichier où un point est écrit. Le dossier
  reste, même vide. Si le fichier reste malgré tout (suppression qui échoue, app tuée entre la
  création et l'écriture), il se relit comme un autre : son `<début>` est pris, et il peut
  être le dernier enregistrement, à 0 partout.
- Un fichier contient 600 points au plus : 10 minutes à un point par seconde. Le 601e point
  gardé ouvre le fichier suivant. Un fichier fermé n'est plus jamais ouvert en écriture, et l'app
  n'ouvre jamais en écriture un fichier qui existe : un fichier abîmé coûte 10 minutes au plus.
  Si le fichier à ouvrir existe déjà, c'est une écriture qui échoue : rien n'est écrit dessus.
- Le nom d'un fichier : `<début>-<numéro>.track`, sur les deux apps :
  `20261224T093000Z-0001.track`.
  - `<début>` est l'instant de début, coupé à la seconde, en UTC : `20261224T093000Z`, et
    `19700101T000000Z` pour l'instant 0. Ni la langue, ni le calendrier, ni le fuseau de
    l'appareil n'y changent rien : le calendrier est le grégorien, les chiffres ceux de
    l'ASCII.
  - Un `<début>` est pris dès qu'un fichier du dossier le porte, quel que soit son numéro. Il
    avance alors d'une seconde, jusqu'à un `<début>` libre : `20261231T235959Z` pris donne
    `20270101T000000Z`.
    Au-delà de `99991231T235959Z`, il n'y a plus de nom : la logique n'en rend aucun, et
    l'enregistrement ne démarre pas.
  - `<numéro>` part de `0001`, sur quatre chiffres au moins : `9999`, puis `10000`.
- Les fichiers d'un enregistrement se lisent dans l'ordre de leur numéro, comparé comme un
  nombre. Le dernier enregistrement est celui dont le `<début>` est le plus grand.
- Démarrer un nouvel enregistrement ne touche à aucun fichier d'un enregistrement passé.
- Les fichiers sont seuls dans leur dossier, dans le stockage privé de l'app. Le dossier est
  créé avec le premier fichier s'il manque (sur iOS, l'app l'a créé avant : « La vie
  privée ») ; s'il ne peut pas l'être, c'est une écriture qui échoue. Absent, il se relit
  comme un dossier vide, sans dernier enregistrement.
- Un nom a cette forme quand l'app aurait pu l'écrire : un `<début>` qui est un instant réel,
  dans les bornes de `time` et sans seconde 60, et un `<numéro>` d'au moins 1, sans zéro de
  trop, de neuf chiffres au plus. Un fichier du dossier dont le nom n'a pas cette forme est
  ignoré, pour la collision comme pour la relecture : `notes.txt`,
  `20261224T093000Z-1.track`, `20261224T093000Z-0000.track`,
  `20261224T093000Z-00001.track`, `20261340T250000Z-0001.track`.

La relecture :
- Elle redonne exactement les points écrits : les mêmes entiers, les mêmes doubles bit pour
  bit (-0,0 reste -0,0), et une altitude absente reste absente.
- Une ligne est lisible quand elle donne un point qui passe les règles 1 à 3. Une ligne
  illisible est ignorée, où qu'elle soit. Un retour chariot (U+000D) avant le saut de ligne
  rend la ligne illisible : l'app n'en écrit pas.
- La dernière ligne d'un fichier est ignorée quand son saut de ligne manque, même si elle se
  lit : elle peut être coupée.
- La relecture ne refait pas les règles 4 à 6.
- Un dernier enregistrement dont aucune ligne ne se lit reste le dernier enregistrement : son
  résumé relu vaut 0 partout.

Le format de la ligne est propre à chaque app au jalon 0 : aucun fichier ne passe d'une app à
l'autre. Le jalon 2 le remplace par le journal que le cœur encode.

## Le résumé

L'app le tient à jour à chaque point, et retrouve ses trois premières valeurs en relisant les
fichiers d'un enregistrement : quand aucune ligne n'est abîmée, les deux donnent les mêmes.

| Valeur | Sens | Texte |
|---|---|---|
| points | Le nombre de points gardés | `tracking.points` |
| durée | Du premier au dernier point gardé, en minutes entières, arrondie vers le bas | `tracking.duration` |
| trou | Le plus long écart entre deux points gardés qui se suivent, en secondes entières, arrondi vers le haut | `tracking.gap` |
| rejetés | Le nombre de points rejetés depuis le début, toutes règles confondues | `tracking.rejected` |

- Sans point : 0, 0, 0. Avec un seul point : durée 0, trou 0.
- Les frontières : un écart de 1 ms donne 1, 10 000 ms donnent 10, et 10 001 ms donnent 11 ;
  59 999 ms de durée donnent 0, et 60 000 ms donnent 1.
- Le résumé relu suit l'ordre des fichiers et des lignes : la durée va de la première ligne
  lisible à la dernière, et le trou se mesure entre deux lignes lisibles qui se suivent.
- Dans un résumé relu, un écart négatif compte pour 0, et une durée négative aussi : cela
  n'arrive que dans un fichier abîmé. Des heures de 0, 120 000 puis 60 000 ms donnent une
  durée de 1 et un trou de 120 ; 60 000, 100 000 puis 0 donnent une durée de 0 et un trou
  de 40.
- Les points rejetés ne sont pas dans les fichiers. Leur nombre vaut pour un enregistrement de
  ce lancement de l'app ; pour un résumé relu, la ligne n'est pas affichée.
- L'essai de 30 minutes est réussi quand la durée vaut 30 au moins et le trou 10 au plus. Un
  trou avec beaucoup de points rejetés accuse le signal, pas le système.

## Le baromètre

- Une mesure : une pression en hectopascals. Android la donne en hPa (`Sensor.TYPE_PRESSURE`) ;
  `CMAltimeter` la donne en kilopascals, que SchussKit multiplie par 10.
- Une mesure est valide quand elle est finie, de 300 à 1 100 hPa, bornes comprises. Une mesure
  non valide est ignorée : elle ne change pas l'état.
- Quatre états :

| État | Quand | À l'écran |
|---|---|---|
| absent | L'appareil n'a pas de baromètre | `barometer.unavailable` |
| refusé | iOS seulement : l'accès aux mouvements est refusé ou restreint | `permission.motion.denied` |
| en attente | Il y a un baromètre, sans mesure valide encore | `barometer.pressure` et `barometer.waiting` |
| mesuré | Une mesure valide est arrivée | `barometer.pressure` et la dernière mesure valide |

- L'ordre du tableau tranche : absent, puis refusé, puis mesuré s'il y a une mesure valide,
  sinon en attente. Android n'atteint jamais l'état refusé : sa logique n'a que les trois
  autres.
- L'état ne dépend que de la présence du capteur, de l'accès et de la dernière mesure valide.
  Une mesure valide compte toujours, quel que soit l'accès quand elle arrive. Un accès refusé
  puis rendu retrouve cette mesure.
- Seul l'état mesuré a une valeur affichée.
- La valeur affichée est en hPa entiers, arrondie au plus proche, la moitié vers le haut
  (`floor(p + 0,5)`) : 1 013,5 donne 1 014 ; 1 013,49, le double juste sous 1 013,5 et
  1 012,5 donnent 1 013.
- L'app lit le baromètre tant que l'écran de la carte est au premier plan, enregistrement ou
  non. Elle ne le lit pas en arrière-plan au jalon 0.
- Sans baromètre, ou sans son accès, l'enregistrement marche quand même.
- Au jalon 0, la pression n'entre pas dans les fichiers : le dénivelé vient au jalon 2.

## L'écran

Sur la carte, un panneau en bas de l'écran :
- le bouton de l'enregistrement : `tracking.start`, puis `tracking.stop` ;
- pendant l'enregistrement, `tracking.recording` ; après une écriture en échec,
  `tracking.error.storage` ;
- le résumé de l'enregistrement en cours, ou du dernier : une ligne par valeur, le texte à
  gauche et le nombre à droite. Sans enregistrement en cours ni dernier enregistrement, il
  n'est pas affiché ;
- le baromètre, selon son état.

Les nombres s'écrivent en chiffres seuls, sans séparateur ni unité : l'unité est dans le texte.

La position :
- Android explique l'autorisation avant de la demander. Au premier appui sur `tracking.start`
  sans l'autorisation exacte, `permission.location.reason` et le bouton
  `permission.location.allow` prennent la place du résumé. Ce bouton lance la demande du
  système. L'explication reste jusqu'à la réponse du système : d'ici là, un appui sur
  `tracking.start` sans l'autorisation exacte ne change rien.
- Sur iOS, l'appui sur `tracking.start` lance la demande du système, qui porte
  `permission.location.reason`, seulement si l'autorisation n'a jamais été tranchée
  (`notDetermined`). Sinon le système ne répondrait pas : l'app lit l'état, et sans
  l'autorisation exacte c'est aussitôt une demande refusée, sans demande en cours.
- Une fois l'autorisation exacte donnée, l'enregistrement démarre aussitôt. Son instant de
  début est alors celui où elle arrive, pas celui de l'appui.
- Tant que le système n'a pas répondu, le panneau ne change pas, et un autre appui ne lance
  pas de seconde demande.
- Le **texte du refus** est `permission.location.approximate` quand l'app a la position
  approximative seule, `permission.location.denied` sinon. Pour l'enregistrement, la position
  approximative vaut un refus.
- Le texte du refus prend la place du résumé dans deux cas seulement : la demande lancée par
  un appui est refusée, ou l'autorisation exacte est retirée pendant un enregistrement
  (« L'enregistrement »). Il y reste jusqu'au prochain appui sur `tracking.start`, tel qu'il
  était à la réponse : il n'est pas recalculé sans appui. Au lancement, sans appui, le panneau
  montre le résumé du dernier enregistrement, quelle que soit l'autorisation.
- Sur Android, le système tue l'app quand l'autorisation est retirée dans les réglages : ce
  cas y est celui de l'app tuée (« L'enregistrement »), et le retrait en cours de route ne
  vaut que sur iOS.
- `tracking.error.storage` et le texte du refus n'ont pas la même place : après une écriture
  en échec, un appui refusé laisse `tracking.error.storage` et met le texte du refus à la
  place du résumé.
- Un refus clôt la demande : l'autorisation donnée plus tard, dans les réglages, ne démarre
  rien sans un nouvel appui.
- Après un refus, tout appui sur `tracking.start` sans l'autorisation exacte fait comme le
  premier : l'app ne compte pas les refus. Sur Android, l'explication et son bouton
  reviennent, et le bouton relance la demande ; si le système ne montre plus sa fenêtre et
  répond par un refus, le texte du refus revient. Sur iOS, rien ne se redemande :
  l'app relit l'état, et le texte du refus est celui de cet état. Avec l'autorisation exacte,
  l'appui démarre l'enregistrement.
- Dans tous ces cas, la carte reste et l'app ne plante pas.

Chaque bouton fait 56 pt de côté au moins, 56 dp sur Android
([vérification](../verification.md)). Les textes viennent de `strings/fr.json`, les couleurs des
jetons.

## Android

- Les positions viennent de `LocationManager.GPS_PROVIDER`, sans les services Google : son heure
  est celle des satellites. L'app demande une position par seconde (1 000 ms, 0 m).
- Le manifeste déclare `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`, `FOREGROUND_SERVICE`,
  `FOREGROUND_SERVICE_LOCATION` et `POST_NOTIFICATIONS`. Jamais `ACCESS_BACKGROUND_LOCATION`.
- L'app demande les deux autorisations de position ensemble, et celle des notifications.
- Le service de premier plan est du type `location`. Il démarre quand l'app est visible, et
  tourne même si la notification est refusée.
- La notification a pour titre `tracking.notification.title`, dans le canal
  `tracking.notification.channel`. Son icône est la couche monochrome de l'icône de l'app
  (`design/dist/icons/android`). Si elle se lit mal dans la barre d'état, le couloir en demande
  une au couloir design.
- Aucun réseau : au jalon 0, le manifeste fusionné n'a pas la permission `INTERNET`. MapLibre
  la déclare : l'app la retire du manifeste fusionné (`tools:node="remove"`).
- Sur l'émulateur, le test ajoute un fournisseur de test nommé `gps`, démarre l'enregistrement,
  éteint l'écran, pousse des points synthétiques dont il choisit les heures, après l'instant de
  début, puis attend le résumé exact : points, durée, trou, rejetés. S'il lui manque un droit ou
  une étape de l'émulateur, l'agent le demande.

## iOS

- `CLLocationManager` : `desiredAccuracy` vaut `kCLLocationAccuracyBest`, `distanceFilter` vaut
  `kCLDistanceFilterNone`, `pausesLocationUpdatesAutomatically` est faux, et
  `allowsBackgroundLocationUpdates` est vrai, avec le mode d'arrière-plan `location`
  (`UIBackgroundModes`). Sans `pausesLocationUpdatesAutomatically` à faux, iOS peut couper les
  positions d'un téléphone posé.
- L'autorisation est « pendant l'utilisation » seulement, et l'enregistrement démarre au premier
  plan. Au jalon 0, l'app ne demande jamais « toujours ».
- `NSLocationWhenInUseUsageDescription` est `permission.location.reason`, et
  `NSMotionUsageDescription` est `permission.motion.reason`. Ces textes ne se recopient pas à la
  main : un test les compare à `strings/fr.json`, comme pour `app.name`. L'orchestrateur
  l'ajoute avec la tranche.
- Le baromètre : `CMAltimeter.isRelativeAltitudeAvailable()` faux donne l'état absent ;
  `CMAltimeter.authorizationStatus()` refusé ou restreint donne l'état refusé.
- Les fichiers ont la protection `completeUntilFirstUserAuthentication` : avec `complete`,
  l'écriture échouerait écran verrouillé.
- La CI teste la logique et les états de l'écran. Elle ne prouve pas l'arrière-plan : l'essai de
  30 minutes se fait sur l'iPhone de l'utilisateur, dehors, en mode avion. Dedans, la précision
  dépasse souvent 50 m, et tout serait rejeté.

## La vie privée

Une trace est une donnée personnelle : elle ne quitte pas le téléphone.
- Les fichiers restent dans le stockage privé de l'app, et l'app les tient hors des
  sauvegardes. Sur Android, le dossier est `recordings`, dans le dossier des fichiers de l'app
  (`Context.filesDir`), jamais sur le stockage externe ; les règles de sauvegarde du manifeste
  l'excluent. Sur iOS, le dossier est `recordings`, dans `Library/Application Support` : hors
  de `Documents`, et hors de `Caches` et de `tmp`, que le système peut vider.
- Sur iOS, avant chaque démarrage, l'app crée ce dossier s'il manque, puis y pose
  `isExcludedFromBackup` et la protection de la section « iOS », qu'il ait existé ou non.
  L'exclusion est posée sur le dossier seul : elle vaut pour ce qu'il contient, un fichier ne
  la porte pas lui-même. Pour iOS, c'est une indication, pas une garantie. Si l'app ne peut
  pas créer le dossier ou le marquer, l'enregistrement ne démarre pas : c'est une écriture qui
  échoue. `tracking.error.storage` s'affiche là où irait `tracking.recording`, jusqu'au
  prochain enregistrement qui démarre. Un enregistrement qui ne démarre pas n'est pas le
  dernier enregistrement : le résumé d'avant reste.
- Aucune position dans un journal, dans les préférences, ni dans la notification.
- Les tests n'utilisent que des points synthétiques.
- Au jalon 0, rien ne supprime un point écrit, sauf désinstaller l'app. L'app ne supprime qu'un
  fichier qu'elle vient de créer et qui ne tient aucun point (« Les fichiers »).

## Ce qui ne doit rien changer

- Aucune requête réseau pendant un enregistrement.
- Un point rejeté ne change ni les fichiers, ni les points, ni la durée, ni le trou.
- Arrêter puis redémarrer ne réécrit aucun fichier.
- Une mesure de pression non valide ne change pas l'état du baromètre.

## Les critères d'acceptation

Les mêmes sur Android et sur iOS :
- chaque règle du filtre, avec ses frontières exactes :
  - `time` : -1 et 253 402 300 800 000 rejetés, 0 et 253 402 300 799 999 gardés ;
  - 90 et -90, 180 et -180 gardés ; le double juste au-delà, l'infini et NaN rejetés ;
  - une précision de 0 et de 50 m gardée ; le double juste au-dessus de 50, une précision
    négative, infinie, NaN et une précision absente rejetés ;
  - une heure égale à l'instant de début gardée, 1 ms avant rejetée ;
  - une heure égale à celle du dernier point gardé rejetée, 1 ms avant aussi, 1 ms après
    gardée ;
  - chaque ligne de la frontière de la vitesse ;
- la première règle enfreinte donne le rejet ;
- chaque distance de référence, à un millimètre près ;
- la conversion du système au point, avec chaque valeur absente ;
- le 600e et le 601e point, le nom des fichiers (l'instant 0 ; un autre fuseau, une autre
  langue et un autre calendrier que ceux de la machine de test, là où un test peut les
  changer) et sa collision (un autre numéro que 0001, le passage d'une année), le fichier
  suivant qui existe déjà, un nom étranger dans le dossier et chaque nom qui n'a pas la forme,
  le dossier absent, l'enregistrement sans point, la relecture, une ligne illisible au
  milieu, la dernière ligne sans saut de ligne ;
- chaque frontière du résumé, et chaque état et frontière du baromètre ;
- une écriture qui échoue arrête l'enregistrement, et un point donné ensuite ne change rien ;
  l'écriture elle-même qui échoue, et pas seulement l'ouverture du fichier : la première du
  premier fichier et celle du 601e point (le fichier ne reste pas, le précédent garde ses 600
  points et le résumé en compte 600), et une suivante, dont le fichier garde ses points ; le
  fichier suivant qui existe déjà reste octet pour octet ;
- la position : chaque cas de « L'écran » (le premier appui, le refus, la position
  approximative, l'appui après un refus, l'autorisation donnée entre-temps, le lancement sans
  appui, une écriture en échec puis un appui refusé ; sur Android, l'appui pendant
  l'explication ; sur iOS, l'appui quand l'autorisation est déjà tranchée, et le retrait en
  cours de route), et l'instant de début quand l'appui a dû demander. L'appui pendant la
  demande se teste dans la logique seulement : la fenêtre du système couvre le bouton ;
- des propriétés : un point gardé est toujours après le précédent ; relire ce qu'on a écrit
  redonne les mêmes points ; les trois premières valeurs du résumé tenu à jour égalent celles
  du résumé relu ; aucune suite de points ne fait planter le filtre.

Android : le test sur l'émulateur de la section « Android », qui retrouve les fichiers dans
`recordings`, sous `filesDir`, et la garde du manifeste sans `INTERNET`. iOS : les réglages de
la section « iOS » sont testés ; un test lit l'emplacement du dossier, son exclusion des
sauvegardes, et la protection sur le dossier et sur des fichiers que l'enregistreur a vraiment
écrits (« La vie privée ») ; il dit ce que le simulateur n'en montre pas. Avec un fichier à la
place du dossier, rien ne démarre. L'essai de 30 minutes reste manuel.

## Ce que le jalon 2 reprend

Ces limites sont connues au jalon 0. Le suivi du jalon 2 les traite dans le cœur :
- une horloge de l'appareil en avance sur celle de la position retarde d'autant le premier
  point (règle 4) ;
- après un recul durable de l'horloge, chaque point est `not_after` jusqu'au prochain
  démarrage ;
- une horloge reculée entre deux enregistrements fait passer l'ancien pour le dernier ;
- l'altitude n'est pas ramenée au niveau de la mer ;
- une ligne vidée vers le système peut se perdre si le téléphone s'éteint d'un coup ;
- sur un vrai téléphone Android, rien n'est prouvé : ni la mise en veille, ni les économies de
  batterie des constructeurs.

## Pas dans cette spec

- Le lissage, le découpage en montées et descentes, les stats, la reconnaissance des pistes,
  l'altitude du baromètre, l'import et l'export GPX : jalon 2, dans le cœur.
- La lecture de HealthKit : elle demande un droit que SideStore ne garde pas en signant l'app.
  Elle est sortie du jalon 0
  ([décision 0021](../decisions/0021-healthkit-hors-du-jalon-0.md)).
