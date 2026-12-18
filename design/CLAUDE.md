# Couloir design

Ces consignes complètent le [`CLAUDE.md`](../CLAUDE.md) de la racine. Le couloir design possède
`design/` et `style/`, et rien d'autre. Ses choix et leurs raisons sont dans la
[décision 0010](../docs/decisions/0010-couloir-design.md) ; l'identité elle-même, dans
[`docs/identite.md`](../docs/identite.md) et la
[décision 0001](../docs/decisions/0001-identite-deux-themes.md).

## Ce que c'est

- `tokens.json` : les jetons décidés, au format DTCG (`$value`, `$type`). Les quatre palettes
  (Givre et Poudreuse, en clair et en sombre), les pistes et leur liseré, l'orange des secours,
  le bandeau, les deux familles de polices et la cible tactile de 56 pt.
- `dist/` : ce que Style Dictionary en génère (`npm --prefix design run build`) et que les apps
  lisent : `schuss-theme.css` (Givre par défaut, Poudreuse par `data-theme="poudreuse"`, le
  sombre par `prefers-color-scheme`, forcé par `data-scheme="light"` ou `"dark"` sur la racine),
  `SchussTokens.swift` et `SchussTokens.kt` (paquet `io.github.quentingimenez.schuss.design`).
- `checks.json` : les paires du test de contraste, par référence aux jetons : le contraste WCAG
  des textes, des pistes et des pictogrammes sur leurs fonds, et l'écart ΔE00 de chaque paire de
  couleurs à garder distinctes (l'accent face à chaque piste, l'orange du SOS face aux pistes…),
  en vision normale et pour trois daltonismes, avec ses exceptions mesurées
  ([décision 0019](../docs/decisions/0019-jaune-du-freeride.md)). `gate.mjs` les mesure avec
  `color.mjs` (WCAG 2, CIELAB, CIEDE2000, Machado 2009) et refuse une exception sans raison,
  périmée ou trop large : le test « the decided palettes pass the gate » les fait passer.
- Les planches (`directions.html`, `chiffres.html`) restent des documents : le code ne les
  importe jamais.

## Les règles du couloir

- **Un jeton se décide d'abord.** `tokens.json` ne transcrit que ce que `docs/identite.md` ou
  une décision a tranché. Une couleur décidée qui échoue au test de contraste ne se corrige
  pas en silence : arrête-toi et dis-le dans ton rapport.
- **`dist/` est un contrat.** Le couloir change `tokens.json` et régénère `dist/` dans sa
  propre PR ; le rapport de fin de cette PR le signale comme un changement de contrat.
  Renommer ou retirer un jeton demande une note dans `docs/decisions/` : les apps le lisent.
- **`dist/` est ce qu'écrit la génération, octet pour octet.** Jamais retouché à la main ;
  l'étape `design-dist` le compare sans l'écraser. Après un changement de `tokens.json` ou de
  `build.mjs`, régénère-le dans Coder et rapporte-le par `scp`.
- **Une paire nouvelle va dans `checks.json`**, par référence, jamais par une couleur recopiée.
- Les dépendances vont dans `design/package.json`, en version exacte, avec leur propre
  `package-lock.json`. Un `overrides` garde son test dans `tests/dependencies.test.mjs`. Une
  exception d'alerte se demande à l'orchestrateur (`scripts/ci/npm-audit-allow-design.json`).
- Il te manque une étape de CI, un outil ou un changement de contrat : arrête-toi et
  demande-le. L'orchestrateur l'ajoute sur `main`, puis tu rebases.

## Commandes

Dans Coder, depuis le worktree de la tâche, avec ta propre copie :
- pendant le travail : `projet run --copy <id> 'npm --prefix design ci --ignore-scripts &&
  npm --prefix design test'` ;
- avant la PR : `projet run --copy <id> 'cargo xtask verify'`, puis
  `projet run --copy <id> 'git add -N . && cargo xtask verify --mutants'`.

`verify` rejoue `.github/workflows/design.yml` : `design-npm`, `design-tests`, `design-dist`,
`design-audit`, et avec `--mutants`, `design-mutation`.

## Tests

- Les tests vont dans `tests/`, un fichier par sujet, et tournent sous `node --test`.
- Les valeurs attendues viennent d'une source citée (Sharma, Machado, WCAG) ou d'un calcul
  donné en commentaire, jamais d'une sortie du code.
- Stryker mute tout le JavaScript de `design/` (`stryker.config.mjs`). Chaque mutant manqué est
  tué par un test, ou justifié à côté du code : `// Stryker disable next-line <mutateur>:
  <raison>`, avec la catégorie (équivalent…) et le risque résiduel. Jamais dans
  `docs/verification.md`, qui est à l'orchestrateur.
