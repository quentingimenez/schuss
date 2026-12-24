# Cadrage

Ce document fixe ce que Schuss doit être avant d'écrire du code : la vision, les décisions
prises, les contraintes vérifiées et leurs sources, et les fonctionnalités par jalon. Il a été
validé le 15 décembre 2026.

## Vision

Une app ouverte à tous, pour toute la France, qui sert à skier :
- une **carte** des domaines skiables, avec les pistes par difficulté, les remontées mécaniques
  et les points d'intérêt ;
- des **itinéraires** dans le domaine ;
- le **suivi** : position en direct, enregistrement de la journée, import GPX, amis sur la carte.

L'usage est d'abord mobile, sur les pistes. L'app est native : Swift sur iPhone (installée par
SideStore, faute de compte Apple Developer) et Kotlin sur Android. Une version web couvre la
préparation et les iPhone sans SideStore.

## Décisions prises

| Sujet | Choix |
|---|---|
| Nom | **Schuss**, dépôt GitHub **public** `quentingimenez/schuss` |
| Collaboration | **WardenPro** en collaborateur. `main` ne change que par PR, sans approbation humaine exigée, avec une CI stricte et rapide |
| Réalisation | Entièrement par des agents : un orchestrateur et des sous-agents, au maximum en parallèle ([organisation](agents.md)) |
| Rigueur de test | Le pipeline de LiveChat, appliqué à Schuss ([vérification](verification.md)) |
| Thème | Celui de l'appareil ; le clair s'il n'y en a pas |
| Identité | Deux thèmes de marque, **Givre** par défaut et **Poudreuse**, avec le logo de Poudreuse et la police de texte de Givre ([décision 0001](decisions/0001-identite-deux-themes.md)) |
| Licence | Code sous MIT/Apache-2.0, paquets de données sous ODbL ([décision 0002](decisions/0002-licence-du-code.md)) |
| Essais Android | Sur émulateur seulement ; le terrain se fait sur iPhone ([décision 0003](decisions/0003-essais-android-sur-emulateur.md)) |
| Plateformes | iPhone (Swift/SwiftUI, installé par SideStore), Android (Kotlin/Compose, APK), site web |
| Technique | Applications natives Swift et Kotlin autour d'un cœur Rust partagé ([architecture](architecture.md)) |
| Public, zone | Ouvert à tous, France entière |
| Suivi | Position en direct, enregistrement de la journée, import GPX, amis sur la carte |

## Contraintes vérifiées et ce qu'elles imposent

| Contrainte | Conséquence pour Schuss |
|---|---|
| **Compte Apple gratuit** (tableau officiel d'Apple [^apple-cap]). Disponibles : modes en arrière-plan, HealthKit, MapKit (sans calcul d'itinéraire). Pas disponibles : notifications push, iCloud, Sign in with Apple, domaines associés (donc pas de liens universels ni de passkeys), Siri, WeatherKit | Le GPS écran verrouillé fonctionne. Apple accorde HealthKit, mais SideStore ne le garde pas en signant l'app : les séances de ski de l'Apple Watch ne sont pas lisibles ([décision 0021](decisions/0021-healthkit-hors-du-jalon-0.md)). Sans push, les positions des amis ne se mettent à jour que quand l'app tourne. Pas de comptes Apple ni de passkeys, d'où des groupes par code d'invitation. La météo vient d'Open-Meteo |
| **SideStore** [^sidestore] : 3 apps actives (SideStore comprise), 10 identifiants d'app par semaine, re-signature tous les 7 jours avec internet | Un seul identifiant d'app, sans extension au début (chaque widget ou Live Activity compte comme une app). Un bandeau dans l'app : « expire dans N jours, rafraîchis avant de partir » |
| **Pas de Mac** | L'app iOS se compile sur les machines macOS de GitHub Actions (gratuites pour un dépôt public) en `.ipa` non signé [^unsigned], que SideStore re-signe. Chaque essai sur iPhone prend environ 15 minutes. Pour limiter ça : un maximum de logique dans un cœur Rust testé sous Linux ; les écrans conçus d'abord sur Android (émulateur sous Windows) puis portés en SwiftUI ; des captures des écrans iOS produites en CI. Si c'est encore trop lent : un Mac mini d'occasion ou un Mac en location |
| iPhone sans SideStore | La version web les couvre : carte, préparation, suivi tant que l'écran reste allumé |
| **Android** : la vérification d'identité des développeurs commence le 30 septembre 2026 dans quatre pays (Brésil, Indonésie, Singapour, Thaïlande) et s'étend partout en 2027 [^android-verif] | Inscrire un compte amateur (gratuit) avant 2027 ; le Play Store (25 $, une seule fois) plus tard |
| **Ouverture des pistes et remontées en temps réel** : aucune donnée ouverte trouvée [^realtime] | Hors périmètre ; plus tard, des signalements faits par les utilisateurs |
| **Relief 3D** : MapLibre Native ne l'a pas encore ; il est sur sa feuille de route [^terrain3d] | Le relief 3D n'existe que sur le web |
| Réseau faible en altitude | Hors-ligne obligatoire : un paquet par station, téléchargé avant d'y aller |
| Données OpenStreetMap et OpenSkiMap sous **ODbL** [^odbl] | Mention « © OpenStreetMap contributors, OpenSkiMap » dans l'app ; les paquets dérivés sont publiés sous ODbL ([données](donnees.md)) |
| Les positions sont des données personnelles (**RGPD**) | Les traces restent sur le téléphone. Le partage avec les amis est volontaire et éphémère, et son serveur est hébergé dans l'UE |
| **GitHub, dépôt personnel** : la file d'attente de merge n'existe que pour les dépôts d'une organisation [^merge-queue] ; l'offre gratuite donne 20 jobs en même temps, dont 5 sur macOS | L'orchestrateur merge une PR à la fois ([organisation](agents.md#merger-sans-file-dattente)). Ces limites fixent la taille des vagues |

## Fonctionnalités par jalon

Proposition validée au cadrage. On peut encore en barrer ou en ajouter. Les jalons sont décrits
dans la [feuille de route](roadmap.md).

| Thème | Fonctionnalité | Jalon |
|---|---|---|
| Accueil | Un accueil guidé qui règle l'app : « à la maison » ou « sur les pistes », la station, le sport (ski, snowboard, les deux), le niveau (de « Tranquille » à « Tout est permis »), l'autorisation de position expliquée avec une image, une démo sur la vraie carte, puis un récapitulatif « Ta station est prête » | J1 |
| Accueil | Avertissement : « Schuss est une aide ; si les panneaux sur place disent autre chose, suis les panneaux » | J1 |
| Réglages | Choix du thème : Givre (par défaut) ou Poudreuse, chacun en clair ou en sombre selon l'appareil | J1 |
| Réglages | Accessibilité : les pictogrammes de difficulté aussi sur la carte, désactivés par défaut. Sans l'option, la couleur dit la difficulté et la légende montre les pictogrammes ([décision 0018](decisions/0018-pictogrammes-de-la-carte.md)) | J1 |
| Séjour | Dates du séjour, rappel la veille au soir (notification locale, possible sans push), carte hors-ligne téléchargée automatiquement | J1 |
| Séjour | Prévention des zones blanches : avant les dates du séjour, une alerte si la carte de la station manque ou n'est plus à jour, avec son téléchargement proposé ; et selon ta position, quand le téléphone approche d'une station dont la carte manque, tant que le réseau passe ([décision 0017](decisions/0017-zones-blanches-et-bluetooth.md)) | J1 |
| Carte | Domaines de toute la France, recherche par station ou par ville | J1 |
| Carte | Pistes colorées par difficulté (vert, bleu, rouge, noir), itinéraires balisés et freeride, nom et numéro | J1 |
| Carte | Remontées par type (télécabine, télésiège, téléski, tapis, téléphérique, funiculaire), avec le sens de montée | J1 |
| Carte | Fiche piste : longueur, dénivelé, pente moyenne et maximale | J1 |
| Carte | Fiche remontée : type, longueur, durée, dénivelé, horaires si connus | J1 |
| Carte | Ombrage du relief et courbes de niveau | J1 |
| Carte | Carte hors-ligne par station | J1 |
| Lieux | Restaurants et bars d'altitude, refuges, toilettes, postes de secours, caisses forfaits | J1 |
| Lieux | Écoles et points de rendez-vous, location, parkings, navettes, points de vue, zones débutants | J1 |
| Position | Ma position en direct, et l'orientation (boussole) | J1 |
| Sécurité | Écran SOS : 112, coordonnées GPS, piste et poste de secours les plus proches | J1 |
| Position | « Tu es sur la piste X » | J2 |
| Suivi | Enregistrement de la journée écran verrouillé, en économisant la batterie | J2 |
| Suivi | Stats : distance, dénivelé négatif (avec le baromètre), vitesse max et moyenne, nombre de descentes, temps sur les remontées | J2 |
| Suivi | Découpage automatique en montées et descentes, et reconnaissance des pistes descendues | J2 |
| Suivi | Historique des journées, import et export GPX | J2 |
| Suivi | Import des séances d'Android (Health Connect), et de l'Apple Watch s'il est possible ([décision 0021](decisions/0021-healthkit-hors-du-jalon-0.md)) | J2 |
| Itinéraires | De A à B (piste, remontée, lieu, sommet), avec une durée estimée selon le niveau | J3 |
| Itinéraires | Contraintes : niveau maximal, éviter les téléskis ou une remontée, préférer les remontées couvertes | J3 |
| Itinéraires | Rentrer avant la fermeture des remontées | J3 |
| Itinéraires | Adaptés au sport : en snowboard, éviter les longs replats et les téléskis | J3 |
| Itinéraires | Guidage pas à pas (« Suis la piste 1a, 400 m »), avec une voix dans les écouteurs (synthèse vocale du téléphone, hors-ligne) pour garder le téléphone dans la veste | J3 |
| Carte | Ski de fond, raquettes, luge, ski de rando, snowparks | J4 |
| Carte | Pente du terrain (plus de 30°, 35° et 40°) | J4 |
| Sécurité | Risque d'avalanche (BRA) du massif | J4 |
| Conditions | Météo, enneigement, isotherme 0 °C, vent en altitude | J4 |
| Conditions | Neige au sommet, estimée par Open-Meteo à l'altitude du sommet et affichée comme une estimation | J4 |
| Amis | Groupes par code d'invitation, positions en direct, point de rendez-vous | J5 |
| Amis | Positions partagées par Bluetooth entre téléphones proches, sans réseau, en plus du serveur, par un maillage à nous où chaque téléphone relaie les messages chiffrés des autres (relais désactivable) ; chaque position montre son âge ([décision 0017](decisions/0017-zones-blanches-et-bluetooth.md)) | J5 |
| Amis | Partager une journée par un lien web | J5 |
| Carte | Relief 3D (web) | plus tard |
| Suivi | Pistes déjà faites (« 80 % des rouges de la station ») | plus tard |
| Suivi | Montres : Apple Watch (app watchOS, qui coûte des identifiants SideStore) et Garmin (Connect IQ, sans compte Apple) | plus tard |
| Conditions | Remontées ouvertes et temps d'attente en direct : il faudrait un partenariat avec les stations ou l'exploitant de leurs données (Gondle le fait, il y a donc une demande) | plus tard |
| Conditions | Ouverture des pistes signalée par les utilisateurs | plus tard |
| Itinéraires | Préparer sa journée sur le web, puis l'envoyer au téléphone | plus tard |

## Hors périmètre

- L'état des pistes et des remontées en temps réel, tant qu'il n'y a ni donnée ouverte ni
  partenariat.
- Les comptes utilisateurs classiques : pas de Sign in with Apple ni de passkeys avec un compte
  Apple gratuit. Les amis passent par des groupes à code d'invitation (J5).
- Les notifications push sur iPhone : seules les notifications locales sont possibles.
- Le relief 3D sur mobile.

## Points ouverts (avant le jalon 0)

Aucun.

Tranchés le 16 décembre 2026 :
- l'**identifiant d'app** : `io.github.quentingimenez.schuss`, sur iOS comme sur Android, choisi
  par l'utilisateur ;
- la **station test** du jalon 0 : Val Cenis, par Termignon (73500 Val-Cenis), choisie par
  l'utilisateur ([décision 0015](decisions/0015-station-test-val-cenis.md)).

Tranchés le 15 décembre 2026 :
- l'identité : deux thèmes, Givre par défaut et Poudreuse, avec des chiffres Atkinson
  Hyperlegible Mono au 8 rééquilibré ([décision 0001](decisions/0001-identite-deux-themes.md)) ;
- la licence du code : MIT/Apache-2.0 ([décision 0002](decisions/0002-licence-du-code.md)) ;
- les téléphones de test : l'émulateur seulement pour Android
  ([décision 0003](decisions/0003-essais-android-sur-emulateur.md)).

## Sources

[^apple-cap]: Apple, [Supported capabilities (iOS)](https://developer.apple.com/help/account/reference/supported-capabilities-ios/), colonne « Apple Developer » (compte gratuit), vérifiée le 15 décembre 2026.
[^sidestore]: SideStore, [FAQ](https://docs.sidestore.io/docs/faq).
[^unsigned]: Codemagic, [build iOS avec `xcodebuild` et `CODE_SIGNING_ALLOWED=NO`](https://docs.codemagic.io/yaml-quick-start/first-signed-build/). La même commande tourne sur GitHub Actions.
[^android-verif]: Google, [Elevating Android security](https://android-developers.googleblog.com/2025/08/elevating-android-security.html) et [Android developer verification](https://developer.android.com/developer-verification).
[^realtime]: Recherche du 15 décembre 2026. On trouve seulement des données statiques : l'[extrait OSM des remontées sur data.gouv.fr](https://www.data.gouv.fr/datasets/openstreetmap-remontees-mecaniques-lignes) et le [catalogue CAIRN du STRMTG](https://wiki.openstreetmap.org/wiki/FR:Key:ref:FR:CAIRN).
[^terrain3d]: MapLibre, [feuille de route : terrain 3D dans MapLibre Native](https://maplibre.org/roadmap/maplibre-native/terrain3d).
[^odbl]: [OpenSkiMap sur le wiki OSM](https://wiki.openstreetmap.org/wiki/OpenSkiMap) et [licence ODbL](https://opendatacommons.org/licenses/odbl/).
[^merge-queue]: GitHub, [Pull request merge queue is now generally available](https://github.blog/changelog/2023-07-12-pull-request-merge-queue-is-now-generally-available/).
