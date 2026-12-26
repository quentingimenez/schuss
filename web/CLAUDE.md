# Couloir web

Ces consignes complètent le [`CLAUDE.md`](../CLAUDE.md) de la racine. Le couloir web possède
`web/`, et rien d'autre. Ses choix et leurs raisons sont dans la
[décision 0011](../docs/decisions/0011-couloir-web.md).

## Ce que c'est

- Une app Vite 8, React 19, TypeScript 6 (strict) et Tailwind 4, avec son `package.json` et son
  `package-lock.json`, en versions exactes.
- `src/lib/` : la logique, sans React. `theme.ts` choisit l'apparence (Givre ou Poudreuse, clair
  ou sombre) depuis la préférence enregistrée et l'appareil ; `strings.ts` donne chaque texte par
  sa clé ; `page.ts` trouve la racine de `index.html` ; `map.ts` montre la carte (MapLibre GL JS 6,
  qui demande WebGL 2) dans la palette de la page, ou dit qu'elle ne peut pas la montrer ;
  `maplibre.ts` charge MapLibre à part, seulement une fois la sonde de WebGL 2 passée ; `pwa.ts`
  fait le manifeste, l'icône provisoire et la barre du navigateur, et inscrit le service worker ;
  `offline.ts` est ce service worker, qui garde la coquille, et calcule sa version et sa liste.
- `src/` : les vues, sans logique. `App.tsx` (la coquille), `main.tsx` (le démarrage), `sw.ts`
  (le service worker, que `vite.config.ts` construit en `/sw.js` avec la liste de la coquille),
  `index.css` (le thème de `design/dist`, Tailwind, et la mise en page dont MapLibre a besoin :
  sa feuille de style écrit ses propres couleurs). `src/tsconfig.json` n'a que le DOM.
- Le style de la carte : un fond seul, de la couleur `--schuss-map-base` de la palette. Le style
  partagé existe (`style/dist/`), mais l'app web ne le lit pas encore : `mapStyle()` le prendra à
  la place de ce fond. L'icône de l'app est provisoire (`icon()`, des jetons) : celles du couloir
  design (`design/dist/icons/`) ne sont pas encore lues non plus.
- `tests/` : les règles du couloir (`rules.ts`), le CSS construit et les dépendances ; `e2e/` :
  Playwright ; `scripts/e2e.mjs` : le build puis Playwright sur un port libre ;
  `scripts/mutate-diff.mjs` : la mutation des lignes changées.

## Ce qu'il lit sans y toucher

`strings/fr.json`, `design/dist/schuss-theme.css`, `contracts/`, `docs/specs/`, et
`style/dist/` quand la carte le lira. Un changement de ces fichiers se demande dans le rapport de
fin.

## Les règles du couloir

Le détail de chaque règle et de son test est dans la
[décision 0011](../docs/decisions/0011-couloir-web.md).

- **Les textes viennent seulement de `strings/fr.json`**, par `text('clé')`, qui rend un `Text`.
  Une vue (un `.tsx`, `main.tsx` compris) n'écrit aucune chaîne, texte JSX compris, sauf
  l'argument de `text()`, un import, un type et la valeur d'un attribut technique (`className`,
  `role`, `type`, `key`, `id`, `data-*`… : la liste fermée de `tests/rules.ts`). Ce qu'elle montre
  (enfant JSX, attribut non technique) est un `Text`, un nombre ou un `ReactNode` reçu, jamais une
  `string` nue. Pas de `{...props}`, pas d'assertion de type (`as`) dans une vue, et aucun cast
  vers `Text` hors de `strings.ts`. Un texte manque : demande-le.
- **Les couleurs viennent seulement du thème.** Les classes de Tailwind (`bg-bg`, `text-text`,
  `bg-card`, `border-line`, `bg-accent`, `text-on-accent`, `bg-sos`…) lisent les variables
  `--schuss-*` ; Tailwind n'a plus sa palette ni ses ombres, et ne lit ses classes que dans
  `src/`. Interdits dans `src/` : une couleur écrite (`#…`, `rgb()`, `oklch()`…), une variable
  `--schuss-*` déclarée, un style hors des classes (`style`, `.style`…), une classe à valeur
  arbitraire (`bg-[red]`, `border-(--x)`, `[color:red]`), tests compris. Le CSS construit
  (`tests/build.test.ts`) n'a aucune couleur hors des variables de `design/dist`, de
  `currentcolor`, de `transparent` et des mots-clés (`inherit`…).
- **La logique va dans `src/lib`, sans React ni JSX** (`tests/lane.test.ts`), et les vues
  l'appellent. Ce qui vient du navigateur (stockage, `matchMedia`) arrive en paramètre, pour se
  tester sous jsdom.
- **Une seule ligne de crédit sur la carte**, dessinée par l'app : l'`attribution` du paquet
  ouvert, sinon `map.attribution`. Elle est toujours visible, sans geste, et ouvre la page de
  copyright d'OpenStreetMap. MapLibre n'affiche pas la sienne : `attributionControl: false`
  ([décision 0020](../docs/decisions/0020-credit-de-la-carte.md)).
- **Aucun réseau dans les tests.** Dans Vitest, `fetch`, `XMLHttpRequest`, `WebSocket` et
  `EventSource` échouent tout de suite (`src/test/setup.ts`). Playwright ne parle qu'à
  `vite preview`, sur un port libre de 127.0.0.1 choisi à chaque lancement : une requête vers une
  autre origine, comparée en entier, comme une erreur de la console, fait échouer le test
  (`e2e/fixtures.ts`).
- Jamais de serveur de développement ni de navigateur sur le PC. Pour prévisualiser l'app, la
  construire dans Coder (`projet run --copy <id> 'npm --prefix web run build'`), ramener son
  `dist/` du chemin de copie que `projet run` affiche à la fin
  (`scp -r <espace>:<copie>/web/dist web/`), puis lancer la configuration `web` de
  `.claude/launch.json`, qui le sert sur 127.0.0.1:4174.
- Un `overrides` garde son test dans `tests/dependencies.test.ts`. Une exception d'alerte se
  demande à l'orchestrateur (`scripts/ci/npm-audit-allow-web.json`).
- La version de `@playwright/test` fixe celle du navigateur, dans l'image Coder et dans la CI
  (`xtask/tests/ci_pins.rs`) : la monter demande à l'orchestrateur de changer l'image.
- Il te manque une étape, un outil ou un changement de contrat : arrête-toi et demande-le.

## Commandes

Dans Coder, depuis le worktree de la tâche, avec ta propre copie :
- pendant le travail : `projet run --copy <id> 'npm --prefix web ci --ignore-scripts &&
  npm --prefix web test'` ;
- de bout en bout : `projet run --copy <id> 'npm --prefix web run e2e'` (le build d'abord) ;
- avant la PR : `projet run --copy <id> 'cargo xtask verify'`, puis
  `projet run --copy <id> 'git add -N . && cargo xtask verify --mutants'`.

`verify` rejoue `.github/workflows/web.yml` : `web-npm`, `web-format`, `web-lint`, `web-types`,
`web-tests`, `web-build`, `web-e2e`, `web-audit`, et avec `--mutants`, `web-mutation`.

## Tests

- Vitest, à côté du code (`src/**/*.test.ts(x)`), sous jsdom, avec Testing Library. Les
  propriétés avec fast-check, et à part, une valeur frontière épinglée par façon de se tromper.
- Playwright, dans `e2e/`, sur l'app construite : ordinateur et Pixel 7, clair et sombre, axe
  sans violation. Les couleurs attendues se lisent dans `design/dist/schuss-theme.css`, les
  textes dans `strings/fr.json` : jamais recopiés dans un test.
- Stryker mute les lignes changées de `src/` (sans les tests ni `main.tsx`, que Playwright
  couvre) et des scripts du couloir, en place. Chaque mutant manqué est tué par un test, ou
  justifié à côté du code, exactement sous cette forme :
  `// Stryker disable next-line <Mutator>: <reason>`, avec la catégorie et le risque résiduel.
