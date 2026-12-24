# Architecture

Chaque choix est donné avec sa raison et, quand il y en a une, l'alternative écartée. Les
contraintes citées sont sourcées dans le [cadrage](cadrage.md#contraintes-vérifiées-et-ce-quelles-imposent).
À partir du jalon 0, chaque nouvelle décision a sa note dans `docs/decisions/` (contexte, choix,
raison).

## Le monorepo

```
core/       Rust, pur, sans I/O : modèle (domaine, piste, remontée, POI), graphe et calcul
            d'itinéraire, traces (parseur GPX, lissage, découpage montée/descente,
            reconnaissance des pistes, stats, temps estimés)
ffi/        core → Swift et Kotlin (UniFFI)
wasm/       core → web (wasm-bindgen)
pipeline/   Rust : OpenSkiMap et OSM France → un paquet par station + un index des stations
style/      un seul style de carte MapLibre, partagé par les trois apps
ios/        SwiftUI + MapLibre Native iOS, CoreLocation (arrière-plan), CMAltimeter
android/    Kotlin + Compose + MapLibre Native Android, service de premier plan, baromètre,
            Health Connect
web/        React 19 + MapLibre GL JS + Vite + Tailwind 4 (comme Arpent), PWA
xtask/      la commande de vérification
contracts/  les contrats entre couloirs (paquet, API du cœur, API serveur)
fixtures/   la station de référence, des traces GPX et des itinéraires attendus
strings/    tous les textes de l'app (fr.json), générés vers iOS, Android et le web
design/     l'identité : jetons, logo, pictogrammes, icônes
docs/       le cadrage, les specs et les décisions
backend/    (J5) le serveur des groupes d'amis
```

Un seul dépôt, parce que les contrats, les fixtures et le cœur sont partagés par toutes les
apps : un changement de contrat et ses effets passent dans la même PR, et la CI relance tous
les couloirs concernés. Chaque dossier a un seul couloir propriétaire ([organisation](agents.md)).

## Les décisions

| Décision | Raison | Alternative écartée |
|---|---|---|
| **Apps natives** : Swift/SwiftUI sur iPhone, Kotlin/Compose sur Android | Choix de l'utilisateur. Le natif donne le GPS en arrière-plan le plus fiable, le baromètre, Health Connect, et une carte fluide | Capacitor (une seule base web) : moins de code, mais le suivi en arrière-plan et la carte native passent par des plugins |
| **Un cœur Rust partagé** (`core/`) | La logique s'écrit et se teste une seule fois (proptest, cargo-fuzz, cargo-mutants), sous Linux dans Coder, et sert au pipeline, à l'iPhone, à Android et au web. Rust est déjà connu, avec sa chaîne de vérification (LiveChat). Sans Mac, c'est aussi ce qui limite les essais iOS lents | La logique écrite trois fois (Swift, Kotlin, TypeScript) : trois fois les bugs et les tests |
| **UniFFI** pour Swift et Kotlin, **wasm-bindgen** pour le web | Une seule description, `contracts/schuss.udl` : UniFFI en génère les liaisons Swift et Kotlin ; celles du web, écrites avec wasm-bindgen, un test les confronte à l'UDL ([décision 0009](decisions/0009-couloir-ffi.md)). Les trois apps voient donc la même API | Écrire les liaisons à la main |
| **Un module de logique sans interface par app** : `android/core` (Kotlin pur), `ios/SchussKit` (package Swift sans UIKit ni SwiftUI), `web/src/lib` | Ce qui reste propre à une app se teste vite et se prête à la mutation, comme le `android/core` de LiveChat. Les vues ne contiennent aucune logique. `swift test` lance `SchussKit` sous Linux dans Coder ([décision 0014](decisions/0014-couloir-ios.md)) | De la logique dans les vues, testable seulement sur simulateur |
| **MapLibre** : Native sur iOS et Android, GL JS sur le web, avec un seul style dans `style/` | Libre, sans jeton ni facturation à l'usage, la même carte partout | Mapbox (payant à l'usage, jeton) ; MapKit (pas sur Android, pas de style commun) |
| **Hors-ligne par paquet de station** : un fichier PMTiles par station, lu en local par MapLibre Native | Le réseau est faible en altitude ; un paquet se télécharge avant d'y aller. À confirmer au J0 ; sinon, les packs hors-ligne intégrés à MapLibre | Tout en ligne |
| **Un pipeline de données** (`pipeline/`, Rust) : OpenSkiMap et OSM France → un paquet par station et un index | Les apps lisent un format stable, défini par `contracts/bundle.schema.json`, au lieu de traiter les données brutes. Le pipeline partage le modèle du cœur | Que chaque app lise directement OSM |
| **Le suivi en natif** : CoreLocation en arrière-plan et CMAltimeter sur iPhone ; un service de premier plan et le baromètre sur Android | Le compte Apple gratuit permet les modes en arrière-plan. HealthKit, qu'il permet aussi, ne passe pas la signature de SideStore ([décision 0021](decisions/0021-healthkit-hors-du-jalon-0.md)). Le baromètre donne un dénivelé plus juste que le GPS | — |
| **Le web** : React 19, MapLibre GL JS, Vite et Tailwind 4, en PWA | La même stack qu'Arpent. Le web couvre la préparation, le relief 3D et les iPhone sans SideStore. TypeScript 6, que le lint avec les types demande, et Tailwind ne connaît que les couleurs du thème ([décision 0011](decisions/0011-couloir-web.md)) | — |
| **Android** : Kotlin et Compose, minSdk 26 (Android 8.0), les ABI 64 bits seulement | `java.time` sans désucrage, pour les fuseaux des stations, et le client de Health Connect, qui demande 26. Le cœur Rust passe par les liaisons UniFFI et JNA ; les textes et les couleurs viennent des contrats, générés ou compilés au build ([décision 0013](decisions/0013-couloir-android.md)) | minSdk 24 : quelques téléphones de plus, mais le désucrage de `java.time` et pas de Health Connect |
| **Le thème suit l'appareil**, le clair par défaut | Le clair sert en plein soleil ; le sombre aussi, pour la batterie des écrans OLED ([identité](identite.md)) | Un thème imposé |
| **Deux thèmes de marque**, Givre par défaut et Poudreuse, choisis dans les réglages | Choix de l'utilisateur sur la planche d'identité. Les jetons portent quatre palettes (deux thèmes × clair et sombre), et le style de carte deux traitements ([décision 0001](decisions/0001-identite-deux-themes.md)) | Un seul thème |
| **Le serveur seulement au J5** : Rust (axum) et Postgres, hébergés dans l'UE | Les jalons 0 à 4 n'en ont pas besoin : les traces restent sur le téléphone (RGPD). Les amis passent par des groupes à code d'invitation, faute de Sign in with Apple | Un backend dès le départ |

## Le flux des données

```
OpenSkiMap (GeoJSON)  ─┐
OSM France (Geofabrik) ─┼─► pipeline/ ─► paquet de station (bundle.schema.json) ─┐
CAIRN (remontées)      ─┘                + index des stations                    │
                                                                                 ▼
Protomaps (fond PMTiles) + relief (IGN ou Copernicus) ─► Cloudflare R2 ─► apps (MapLibre)
                                                                                 ▲
                                    core/ (Rust) ─► ffi/ (Swift, Kotlin), wasm/ ─┘
```

- Le cœur lit le paquet d'une station, en construit le graphe (pistes, remontées, nœuds) et
  calcule les itinéraires et les traces.
- Les apps affichent la carte avec le style commun et appellent le cœur pour tout le reste.
- La météo (Open-Meteo) est lue par les apps. Le bulletin d'avalanche est publié chaque jour en
  JSON statique par une tâche GitHub Actions. Le détail est dans [données](donnees.md).

## Les contrats entre couloirs

| Contrat | Ce qu'il fixe | Utilisé par |
|---|---|---|
| `contracts/bundle.schema.json` | Le format du paquet d'une station | pipeline (écrit), core (lit) |
| `contracts/schuss.udl` | L'API du cœur exposée à Swift, Kotlin et au web | core, ffi, ios, android, web |
| `contracts/api.openapi.yaml` | L'API du serveur (J5) | backend, apps |
| `strings/fr.json` | Tous les textes de l'app | ios, android, web |
| `design/dist/` | Les jetons d'identité générés (CSS, Swift, Kotlin) | ios, android, web |
| `fixtures/` | La station de référence, les traces et les itinéraires attendus | tous les couloirs |

Les contrats ont une version. Seul l'orchestrateur les change, avec une note dans
`docs/decisions/`. Les fixtures dorées (`fixtures/golden/`) sont gelées.

## La distribution

| Plateforme | Canal |
|---|---|
| iPhone | Un `.ipa` non signé, construit par la CI macOS, publié dans les releases GitHub. Une source SideStore (un JSON sur GitHub Pages) propose les mises à jour |
| Android | Un APK dans les releases GitHub (compatible Obtainium). F-Droid et le Play Store plus tard |
| Web | Cloudflare Pages |
| Données | Les paquets de station et le fond de carte sur Cloudflare R2 |
| Serveur (J5) | Rust (axum) et Postgres, hébergés dans l'UE |
