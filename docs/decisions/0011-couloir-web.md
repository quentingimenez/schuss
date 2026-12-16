# 0011 : l'ouverture du couloir web

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

Le web est la troisième app : préparation de la journée, relief 3D, iPhone sans SideStore
([architecture](../architecture.md)). Sa PR d'ouverture
([décision 0006](0006-ouverture-des-couloirs.md)) pose le squelette, un premier vrai test et
toutes ses étapes de CI, avant la vague 1. Elle lit deux contrats : les textes
(`strings/fr.json`) et le thème (`design/dist/schuss-theme.css`,
[décision 0010](0010-couloir-design.md)).

## Choix

**Vite, React 19, TypeScript strict et Tailwind 4, comme Arpent.** `web/` a son propre
`package.json` et son lockfile, en versions exactes, comme `design/`. TypeScript est en mode
strict, avec `exactOptionalPropertyTypes` et `noUncheckedIndexedAccess`.

**TypeScript 6.0.3, pas 7.** La 7 est la dernière, mais typescript-eslint 8.76.0 demande
TypeScript inférieur à 6.1 : sans lui, pas de lint avec les types (`strictTypeChecked`). La 6
n'ajoute plus les types de `node_modules/@types` d'office : ils sont nommés. L'app tourne dans le
navigateur : `src/tsconfig.json` n'a que le DOM et `vite/client`, sans les types de Node, et ESLint
ne lui donne que les globales du navigateur ; `tsconfig.json`, pour les tests, les scripts et les
configurations, ajoute `node`. `npm run typecheck` passe les deux. `@types/node` suit la version
majeure du Node du couloir (24), ce qu'un test vérifie dans `web.yml`.

**Le thème de `design/dist` tel quel, et Tailwind sans sa palette ni ses ombres.**
`src/index.css` importe le CSS du contrat sans le copier. `@theme inline` retire toutes les
couleurs de Tailwind (`--color-*: initial`) et donne aux utilitaires les variables `--schuss-*`
seulement : `bg-bg` écrit `var(--schuss-bg)`, et `bg-red-500` n'existe plus. Il retire aussi ses
ombres (`--shadow-*`, `--inset-shadow-*`, `--drop-shadow-*`, `--text-shadow-*`), qui portent
leur propre noir : l'identité n'en a pas. Tailwind ne lit ses classes que dans `src/`
(`source(none)`, puis `@source '.'`), pas dans les chaînes des tests.

Ce qui est imposé, et par quel test :
- le CSS construit (`tests/build.test.ts`, avec en plus les classes de la palette et des ombres
  de Tailwind) n'a aucune couleur hors du thème : en dehors des variables `--schuss-*` de
  `design/dist`, une déclaration n'écrit ni couleur hexadécimale (sauf le noir transparent, que
  le minifieur écrit pour `transparent`), ni `rgb()`, `hsl()`, `oklch()` et les autres fonctions
  qui font une couleur, ni couleur nommée ou système, ni `var(--schuss-…)` d'une variable que
  `design/dist` ne définit pas. Restent permis : les variables du thème, `currentcolor`,
  `transparent`, les mots-clés (`inherit`…) et `color-mix()` de ces seuls éléments. Une classe
  de Tailwind qui utilise ses anneaux (`ring-*`) apporte son blanc et son noir : elle est refusée
  de fait ;
- les sources (`tests/lane.test.ts`, `tests/rules.ts`) : aucune couleur écrite dans `src/`,
  aucune variable `--schuss-*` déclarée hors de `design/dist`, aucun style hors des classes
  (l'attribut `style`, `.style`, `cssText`, `setProperty`, `insertRule`,
  `adoptedStyleSheets`, la chaîne `'style'`), et aucune classe à valeur arbitraire (`-[…]`,
  `-(…)`, `[propriété:valeur]`) dans une chaîne de `src/`, tests compris.

**L'apparence se choisit dans `src/lib/theme.ts`, sans React.** Givre par défaut, dans le schéma
de l'appareil ; une préférence enregistrée (JSON sous `schuss.appearance`) l'emporte champ par
champ. Une valeur inconnue, un JSON illisible ou un stockage refusé par le navigateur se lisent
comme « rien d'enregistré ». Le module pose `data-theme` et `data-scheme` sur la racine, que le
CSS du contrat lit, et suit l'appareil. L'écran de réglages viendra à la vague 2 ; le format
enregistré est déjà épinglé par un test.

**Les textes, lus au build et typés.** `src/lib/strings.ts` importe `strings/fr.json` : une clé
absente est une erreur de `tsc`. `text()` rend un `Text`, une chaîne marquée que lui seul fait.
`tests/lane.test.ts` passe chaque vue (chaque `.tsx` de `src/`, `main.tsx` compris) au
compilateur et refuse :
- toute chaîne écrite, texte JSX compris, sauf l'argument de `text()`, le chemin d'un import, un
  type, et la valeur d'un attribut technique (liste fermée dans `tests/rules.ts` : `className`,
  `role`, `type`, `key`, `id`, `href`, `src`, les `aria-*` qui ne se lisent pas, `data-*`…) ;
- toute valeur montrée (enfant JSX, ou attribut non technique) dont le type est une chaîne sans
  la marque de `Text` : une constante de `src/lib`, une prop `string`, `any`. Un `ReactNode` reçu,
  comme `children`, se vérifie là où il est écrit ;
- un attribut étalé (`{...props}`) et toute assertion de type (`as`) dans une vue, et hors de
  `strings.ts`, tout cast vers `Text`.

Un nombre se montre tel quel. Une donnée du paquet (le nom d'une piste, vague 1) aura son propre
type marqué, donné par `src/lib`.

**Vitest, Playwright et axe.** Vitest tourne sous jsdom, avec Testing Library et fast-check.
Playwright teste l'app construite, servie par `vite preview` sur 127.0.0.1, sur un ordinateur et
un Pixel 7, en clair et en sombre : textes, couleurs lues dans le CSS du contrat, axe sans
violation, Poudreuse enregistrée, changement de schéma de l'appareil. Une erreur de console ou
une requête vers une autre origine fait échouer le test.

**Le navigateur de Playwright, à la version du lockfile.** La CI l'installe par une commande hors
des étapes (`PLAYWRIGHT_INSTALL` dans `xtask/src/verify.rs`), admise mot pour mot par le test
anti-divergence : elle installe des paquets système avec `sudo`, ce que `verify` ne fait pas.
L'image Coder a le même Chromium dans `/opt/ms-playwright`, et `ci_pins` vérifie que les deux
suivent `@playwright/test`. Seul le « headless shell » est installé (`--only-shell`), ce que
lance Playwright sans écran.

**Stryker sur les lignes changées, en place.** `scripts/mutate-diff.mjs` donne à Stryker les
lignes de `src/` et des scripts du couloir (`scripts/*.mjs`, sans leurs tests) changées depuis la
base commune avec `origin/main` (ou la base de la PR), et passe en le disant quand il n'y en a
pas. Sa dernière ligne donne le nombre de mutants testés, lu dans le rapport JSON de Stryker, et
`cargo xtask verify` le reporte. Stryker tourne en place (`inPlace`) : l'app importe ses contrats
hors de `web/`, qu'un bac à sable un niveau plus bas ne trouverait pas ; Stryker restaure les
fichiers ensuite. Les tests qui lancent un script dans un processus enfant lui passent le mutant
actif. Seuil : 100 %.

**Les tests de bout en bout sur un port libre.** `npm run e2e` (`scripts/e2e.mjs`) construit
l'app, s'arrête si le build échoue, puis donne à Playwright un port libre de 127.0.0.1
(`E2E_PORT`) : les copies de l'espace Coder partagent leur réseau, et deux lancements en même
temps ne se gênent plus. Playwright refuse une requête dont l'origine n'est pas celle de
`vite preview`, comparée en entier (`e2e/origin.ts`).

**Aucune requête dans Vitest.** `src/test/setup.ts` remplace `fetch`, `XMLHttpRequest`,
`WebSocket` et `EventSource` par des fonctions qui échouent tout de suite, ce que
`tests/network.test.ts` vérifie.

**Les alertes npm, comme design.** Stryker tire minimatch et qs dans des versions touchées : des
`overrides` les ferment (minimatch 11.0.13, qs 6.17.2 sous typed-rest-client), gardés par un
test. `scripts/ci/npm-audit-allow-web.json` part vide.

## Les versions

| Outil | Version |
|---|---|
| Node | 24.24.0 (celle du dépôt) |
| React, React DOM | 19.3.1 |
| Vite | 8.4.4 |
| `@vitejs/plugin-react` | 6.3.1 |
| TypeScript | 6.0.3 |
| Tailwind, `@tailwindcss/vite` | 4.3.5 |
| ESLint | 10.17.0 |
| typescript-eslint | 8.76.0 |
| `eslint-plugin-react-hooks` | 7.1.1 |
| `@types/node` | 24.19.5 (la majeure de Node) |
| Prettier | 3.10.3 |
| Vitest | 5.1.2 |
| jsdom | 31.3.0 |
| Testing Library (DOM, React, jest-dom) | 10.4.2, 16.3.3, 8.0.0 |
| fast-check | 4.11.0 |
| Playwright (`@playwright/test`) | 1.66.0 |
| `@axe-core/playwright` | 4.14.1 |
| Stryker et son runner Vitest | 10.1.1 |

## Pas encore

- la carte MapLibre GL JS et le style de `style/` : vague 1 ;
- le cœur en wasm (`wasm/`, couloir ffi) : vague 1 ;
- la PWA (manifeste, service worker, hors-ligne) : vague 1 ;
- les polices (Archivo, Schuss Mono) : quand le couloir design les livre ;
- les réglages (choix du thème et du schéma) : vague 2 ;
- l'exploration au hasard avec Bombadil, en avertissement : vague 1.
