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
  groupe, et rien n'est gardé après la journée. La spec J5 dira comment les positions sont
  chiffrées entre les membres du groupe.
- Les modes d'arrière-plan Bluetooth d'iOS sont des réglages de l'app, pas des droits réservés à
  un compte payant : ils restent possibles avec un compte Apple gratuit.
- À essayer au début de J5, avant d'écrire la spec :
  - la portée réelle sur les pistes ;
  - la découverte entre un iPhone et un Android quand l'app est en arrière-plan, qu'iOS limite ;
  - la consommation de batterie sur une journée.

## Conséquences

- Le [cadrage](../cadrage.md) et la [feuille de route](../roadmap.md) les listent en J1 et en J5.
- La spec du séjour (J1) et celle des amis (J5) les détaillent, avec leurs critères d'acceptation
  sur les trois plateformes.
