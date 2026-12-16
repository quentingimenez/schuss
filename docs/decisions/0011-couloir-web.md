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
n'ajoute plus les types de `node_modules/@types` d'office : `vite/client` et `node` sont nommés
dans `tsconfig.json`.

**Le thème de `design/dist` tel quel, et Tailwind sans sa palette.** `src/index.css` importe le
CSS du contrat sans le copier. `@theme inline` retire toutes les couleurs de Tailwind
(`--color-*: initial`) et donne aux utilitaires les variables `--schuss-*` seulement : `bg-bg`
écrit `var(--schuss-bg)`, et `bg-red-500` n'existe plus. Un test refuse une couleur écrite dans
`src/` et une variable absente du thème.

**L'apparence se choisit dans `src/lib/theme.ts`, sans React.** Givre par défaut, dans le schéma
de l'appareil ; une préférence enregistrée (JSON sous `schuss.appearance`) l'emporte champ par
champ. Une valeur inconnue, un JSON illisible ou un stockage refusé par le navigateur se lisent
comme « rien d'enregistré ». Le module pose `data-theme` et `data-scheme` sur la racine, que le
CSS du contrat lit, et suit l'appareil. L'écran de réglages viendra à la vague 2 ; le format
enregistré est déjà épinglé par un test.

**Les textes, lus au build et typés.** `src/lib/strings.ts` importe `strings/fr.json` : une clé
absente est une erreur de `tsc`. Un test, avec l'API du compilateur, refuse tout texte écrit dans
une vue.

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
lignes de `src/` changées depuis la base commune avec `origin/main` (ou la base de la PR), et
passe en le disant quand il n'y en a pas. Stryker tourne en place (`inPlace`) : l'app importe ses
contrats hors de `web/`, qu'un bac à sable un niveau plus bas ne trouverait pas ; Stryker
restaure les fichiers ensuite. Seuil : 100 %.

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
