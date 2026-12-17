# 0017 : prévenir les zones blanches, partager par Bluetooth

- Date : 17 décembre 2026
- Statut : accepté

## Contexte

En altitude, le réseau manque souvent. Le cadrage le prévoit déjà : chaque station a son paquet
hors-ligne, téléchargé avant d'y aller, et un rappel la veille au soir
([cadrage](../cadrage.md#fonctionnalités-par-jalon)). Deux trous restaient :
- quelqu'un qui oublie de télécharger la carte s'en rend compte sur place, sans réseau ;
- entre amis (J5), les positions passent par le serveur : sans réseau, on ne voit plus personne.

Le 17 décembre 2026, l'utilisateur a demandé : « ajoute le partage par Bluetooth au J5 et la
prévention en cas de zone blanche avant les dates prévues et aussi selon la position de
l'utilisateur ».

## Choix

**1. La prévention des zones blanches (J1, avec le séjour).**
- Avant les dates du séjour : une notification locale si la carte de la station manque ou si une
  version plus récente existe, avec le téléchargement proposé. Elle complète le rappel de la veille
  au soir.
- Selon la position : quand le téléphone approche d'une station dont la carte manque, et tant que
  le réseau passe encore, la même alerte.
- Les notifications sont locales : elles marchent sans push, donc aussi sur un iPhone installé par
  SideStore.
- La position en arrière-plan demande l'autorisation « Toujours ». L'accueil guidé l'explique, et
  elle reste un choix. Sans elle, seule l'alerte liée aux dates fonctionne.
- Les moyens, à confirmer dans la spec du séjour :
  - iPhone : la surveillance de régions de CoreLocation (au plus 20 régions, donc les stations du
    séjour et les plus proches) ou les changements de position importants ;
  - Android : les alertes de proximité du système (`LocationManager`), sans les services Google,
    pour garder la porte ouverte à F-Droid ;
  - web : rien en arrière-plan ; l'alerte ne s'affiche que page ouverte.
- Les textes de ces alertes s'ajouteront à `strings/fr.json` avec la spec.

**2. Le partage des positions par Bluetooth (J5).**
- Entre téléphones proches du même groupe, sans réseau, en plus du partage par le serveur.
- Chaque position montre son âge (« il y a 3 min »), qu'elle vienne du serveur ou du Bluetooth.
- Les règles de vie privée ne changent pas : le partage est volontaire et éphémère, limité au
  groupe, et rien n'est gardé après la journée.
- Les modes d'arrière-plan Bluetooth d'iOS sont des réglages de l'app, pas des droits réservés à
  un compte payant : ils restent possibles avec un compte Apple gratuit.

**3. Un vrai réseau maillé, avec un protocole à nous (J5).** Choix de l'utilisateur, le
17 décembre 2026 : « ok, go pour un protocole maison avec relai entre inconnu pour un vrai
réseau mesh (option désactivable) ».
- **Un protocole à nous.**
  - Ni Briar (GPLv3, pas d'iOS) ni Berty (un nœud Go et libp2p, trop lourd pour l'app).
  - Le format des messages, le chiffrement, la mise en attente puis le relais, et la fusion des
    positions par âge vivent dans le cœur Rust : testés, fuzzés et mutés comme le reste.
  - Seul le transport Bluetooth Low Energy est natif, en Swift et en Kotlin.
  - bitchat (maillage BLE sur iOS et Android) et Berty servent de références pour le transport.
    Leur licence se vérifie avant de reprendre la moindre ligne.
- **Les relais.**
  - Tout téléphone qui a Schuss relaie les messages chiffrés des groupes qu'il ne peut pas lire,
    y compris ceux d'inconnus.
  - Le relais est activé par défaut, et chacun peut le désactiver dans les réglages.
- **La vie privée.**
  - Les messages sont chiffrés de bout en bout avec la clé du groupe, échangée par le code
    d'invitation ou un QR code.
  - Les identifiants Bluetooth changent régulièrement, pour qu'un relais ne puisse pas suivre une
    personne.
  - Chaque message a une durée de vie et un nombre de sauts maximal.
  - Un relais ne garde aucune position au-delà de son tampon.
- **La portée** est celle de la radio, pas du protocole : de 10 à 100 m environ en BLE, moins à
  travers le corps et le relief. Le maillage l'étend de proche en proche, et l'âge de chaque
  position dit à quel point elle est fraîche.
- **Un essai sur de vrais téléphones ouvre J5, et décide de la suite** :
  - la portée, téléphone en poche et en main ;
  - la découverte entre un iPhone et un Android quand l'app est en arrière-plan, qu'iOS limite ;
  - la batterie sur une journée, avec un balayage par intervalles.

## Conséquences

- Le [cadrage](../cadrage.md) et la [feuille de route](../roadmap.md) les listent en J1 et en J5.
- La spec du séjour (J1) et celle des amis (J5) les détaillent, avec leurs critères d'acceptation
  sur les trois plateformes.
