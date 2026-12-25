# Feuille de route

Six jalons, de J0 à J5. Chacun se termine par ta validation : essais sur appareil et revue de
l'expérience. Les fonctionnalités de chaque jalon sont listées dans le
[cadrage](cadrage.md#fonctionnalités-par-jalon). Le tableau de bord à jour est sur GitHub
(tickets, jalons, Project), dès la vague 0 du jalon 0.

## J0 : fondations et essais des risques

Le dépôt, le devcontainer Coder, `cargo xtask verify`, la CI (Linux et macOS), et une app
« carte vide » sur les trois plateformes. Le but est de lever tôt les risques qui pourraient
remettre l'architecture en cause.

**Critères de sortie**
- L'`.ipa` construit en CI s'installe par SideStore sur ton iPhone.
- 30 minutes d'enregistrement GPS écran verrouillé, sans trou de plus de 10 s.
- Le baromètre de l'iPhone donne des valeurs.
- En mode avion, la carte d'une station s'affiche sur l'iPhone et sur l'émulateur Android.
- Sur l'émulateur Android, le service de premier plan enregistre des positions injectées, écran
  éteint : des points synthétiques, poussés par un fournisseur de test
  ([spec](specs/enregistrement.md#android),
  [décision 0003](decisions/0003-essais-android-sur-emulateur.md)).
- Le pipeline produit le paquet de la station test, Val Cenis
  ([décision 0015](decisions/0015-station-test-val-cenis.md)).
- On mesure la connexité du graphe : la part des pistes reliées à une remontée.
- L'identité visuelle est déclinée en jetons (`design/tokens.json`) pour ses deux thèmes, Givre
  et Poudreuse, en clair et en sombre, et en icônes d'app. Le test de contraste passe sur les
  quatre palettes ([décision 0001](decisions/0001-identite-deux-themes.md)).
- Le pipeline de LiveChat est en place dans chaque couloir
  ([vérification](verification.md)) :
  - `cargo xtask verify` (avec son test anti-divergence) et `--mutants` ;
  - les propriétés, les graines du fuzz et les fixtures dorées ;
  - Pitest, Stryker et Muter ;
  - `ci-gate` et la nightly avec sa baseline.

  On teste les tests : un sabotage volontaire du produit à chaque étage fait bien échouer
  `ci-gate`.

**Découpage en vagues**
- **Vague 0** (l'orchestrateur seul, dans l'ordre) :
  - le dépôt GitHub, ses règles, l'invitation de WardenPro et le tableau de bord ;
  - `verify`, la CI et le devcontainer ;
  - les contrats (format 1 du paquet, API 1 du cœur, textes, spec de la connexité) et la
    station de référence ;
  - l'ouverture de chaque couloir, une PR chacun, dans l'ordre core, pipeline, ffi, design,
    puis web, android et ios en parallèle
    ([décision 0012](decisions/0012-ouverture-parallele-des-apps.md)) : son squelette, un
    premier vrai test, toutes ses étapes de CI du jalon 0 et leur reprise dans `verify`, ses
    outils dans l'image Coder et son `CLAUDE.md`
    ([décision 0006](decisions/0006-ouverture-des-couloirs.md)) ;
  - les fiches de tâche de la vague 1.
- **Vague 1**, sept tâches en parallèle, en deux workflows :
  - core : modèle, lecture du paquet, connexité ;
  - pipeline : le paquet de la station test ;
  - ffi : l'API 1 du cœur exposée à Swift, Kotlin et au web ;
  - ios : coque, carte, GPS en arrière-plan, baromètre ;
  - android : coque, carte, service GPS, baromètre ;
  - web : coque, carte, PWA ;
  - design : la déclinaison de l'identité choisie.
- **Vague 2**, l'intégration : les trois apps affichent la station de référence à travers le
  cœur, hors-ligne. Le crédit de la carte devient celui du paquet ouvert
  ([décision 0020](decisions/0020-credit-de-la-carte.md)). Avant elle, l'API 2 du cœur donne ce
  que la carte dessine. Puis tes essais sur iPhone.

## J1 : la carte

Tout ce qui est marqué J1 dans le cadrage, sur les trois plateformes, avec l'identité et le
style de carte : l'accueil guidé, la carte de toute la France, les fiches piste et remontée,
les lieux, la position, le hors-ligne, la prévention des zones blanches (avant le séjour et à
l'approche d'une station) et l'écran SOS.

À partir de J1, chaque fonctionnalité a sa spec (`docs/specs/<fonction>.md`), puis une tâche par
plateforme, plus le cœur ou le pipeline si besoin, toutes en parallèle. Par exemple : l'accueil
×3, la carte et son style, les lieux (pipeline), la recherche (cœur), le hors-ligne ×3, l'écran
SOS ×3.

## J2 : le suivi

L'enregistrement de la journée écran verrouillé, les stats, le découpage en montées et
descentes, la reconnaissance des pistes, l'historique, l'import et l'export GPX, l'import
Health Connect, et celui des séances de l'Apple Watch s'il est possible
([décision 0021](decisions/0021-healthkit-hors-du-jalon-0.md)).

## J3 : les itinéraires

Le calcul d'itinéraire avec ses contraintes (niveau, sport, remontées à éviter, heure de
fermeture), la durée estimée et le guidage pas à pas avec la voix. C'est du pur cœur Rust : il
avance en parallèle de J2.

## J4 : les conditions et la sécurité

Le bulletin d'avalanche du massif, la météo, l'enneigement, la neige estimée au sommet, la pente
du terrain, et les autres activités (ski de fond, raquettes, luge, ski de rando, snowparks).

## J5 : entre amis

Le serveur (Rust, axum, Postgres, hébergé dans l'UE), les groupes par code d'invitation, les
positions en direct, par le serveur et, sans réseau, par un maillage Bluetooth à nous (relais
entre téléphones, désactivable, après un essai de portée et de batterie), le point de
rendez-vous et le partage d'une journée par un lien web. Un
canary précède chaque déploiement, jamais sans ton go explicite.

## Plus tard

Le relief 3D sur le web, les pistes déjà faites, les montres (Apple Watch, Garmin), l'état des
remontées en direct (avec un partenariat), l'ouverture des pistes signalée par les
utilisateurs, la préparation de la journée sur le web.
