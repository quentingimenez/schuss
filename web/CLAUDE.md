# Couloir web

Ces consignes complètent le [`CLAUDE.md`](../CLAUDE.md) de la racine. Le couloir web possède
`web/`, et rien d'autre. Ses choix et leurs raisons sont dans la
[décision 0011](../docs/decisions/0011-couloir-web.md).

## Ce que c'est

- Une app Vite 8, React 19, TypeScript 6 (strict) et Tailwind 4, avec son `package.json` et son
  `package-lock.json`, en versions exactes.
- `src/lib/` : la logique, sans React. `theme.ts` choisit l'apparence (Givre ou Poudreuse, clair
  ou sombre) depuis la préférence enregistrée et l'appareil ; `strings.ts` donne chaque texte par
  sa clé.
- `src/` : les vues, sans logique. `App.tsx` (la coquille), `main.tsx` (le démarrage),
  `index.css` (le thème de `design/dist` et Tailwind).
- `tests/` : les règles du couloir et les dépendances ; `e2e/` : Playwright ;
  `scripts/mutate-diff.mjs` : la mutation des lignes changées.

## Ce qu'il lit sans y toucher

`strings/fr.json`, `design/dist/schuss-theme.css`, `contracts/`, `docs/specs/`, et `style/` quand
il existera. Un changement de ces fichiers se demande dans le rapport de fin.

## Les règles du couloir

- **Les textes viennent seulement de `strings/fr.json`**, par `text('clé')`. Une vue n'écrit
  aucun texte : `tests/lane.test.ts` refuse un texte JSX, une chaîne entre accolades, et la
  valeur écrite d'un `alt`, `title`, `placeholder` ou `aria-label`. Un texte manque : demande-le.
- **Les couleurs viennent seulement du thème.** Les classes de Tailwind (`bg-bg`, `text-text`,
  `bg-card`, `border-line`, `bg-accent`, `text-on-accent`, `bg-sos`…) lisent les variables
  `--schuss-*` ; Tailwind n'a plus sa propre palette. Aucune couleur écrite dans `src/` (`#…`,
  `rgb()`, `oklch()`…), et chaque variable lue existe dans `design/dist/schuss-theme.css` : le
  même test le vérifie.
- **La logique va dans `src/lib`, sans React**, et les vues l'appellent. Ce qui vient du
  navigateur (stockage, `matchMedia`) arrive en paramètre, pour se tester sous jsdom.
- **Aucun réseau dans les tests.** Vitest ne fait aucune requête. Playwright ne parle qu'à
  `vite preview` sur 127.0.0.1:4180 : une requête vers une autre origine, comme une erreur de la
  console, fait échouer le test (`e2e/fixtures.ts`).
- Jamais de serveur de développement ni de navigateur sur le PC. L'orchestrateur prévisualise
  l'app avec la configuration `web` de `.claude/launch.json`.
- Un `overrides` garde son test dans `tests/dependencies.test.ts`. Une exception d'alerte se
  demande à l'orchestrateur (`scripts/ci/npm-audit-allow-web.json`).
- La version de `@playwright/test` fixe celle du navigateur, dans l'image Coder et dans la CI
  (`xtask/tests/ci_pins.rs`) : la monter demande à l'orchestrateur de changer l'image.
- Il te manque une étape, un outil ou un changement de contrat : arrête-toi et demande-le.

## Commandes

Dans Coder, depuis le worktree de la tâche, avec ta propre copie :
- pendant le travail : `projet run --copy <id> 'npm --prefix web ci --ignore-scripts &&
  npm --prefix web test'` ;
- de bout en bout : `projet run --copy <id> 'npm --prefix web run build &&
  npm --prefix web run e2e'` ;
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
  couvre), en place. Chaque mutant manqué est tué par un test, ou justifié à côté du code :
  `// Stryker disable next-line <mutateur>: <raison>`, avec la catégorie et le risque résiduel.
