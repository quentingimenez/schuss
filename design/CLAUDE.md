# Couloir design

Ces consignes complètent le [`CLAUDE.md`](../CLAUDE.md) de la racine. Le couloir design possède
`design/` et `style/`, et rien d'autre. Ses choix et leurs raisons sont dans la
[décision 0010](../docs/decisions/0010-couloir-design.md) ; l'identité elle-même, dans
[`docs/identite.md`](../docs/identite.md) et la
[décision 0001](../docs/decisions/0001-identite-deux-themes.md).

## Ce que c'est

- `tokens.json` : les jetons décidés, au format DTCG (`$value`, `$type`). Les quatre palettes
  (Givre et Poudreuse, en clair et en sombre), les pistes, jaune du freeride compris, et leur
  liseré, l'orange des secours, le bandeau, l'échelle typographique, l'espacement, les rayons et
  la cible tactile de 56 pt.
- `marks.mjs` et `pictograms/` : le logo, les icônes d'app et les pictogrammes des remontées, des
  lieux et des niveaux. Le build les écrit dans `dist/logo/`, `dist/icons/` et
  `dist/pictograms/`.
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
- `../style/` : le style MapLibre de la carte
  ([décision 0016](../docs/decisions/0016-style-de-carte.md)). `style.mjs` le construit depuis
  les jetons de `dist/` et les difficultés du contrat. `build.mjs` écrit `style/dist/*.json`, que
  les apps lisent, et la page de revue `style/review.html` : la station de référence et Val Cenis
  dans les quatre palettes. Après un changement de `dist/`, régénère-les aussi.
- Les planches (`directions.html`, `chiffres.html`) restent des documents : le code ne les
  importe jamais.

## Ce qu'il lit sans y toucher

- `docs/identite.md`, et les décisions qui la complètent ;
- `contracts/bundle.schema.json` : les difficultés, et les types de remontées et de lieux qui ont
  un pictogramme ;
- `contracts/README.md` : le tableau des difficultés ;
- `fixtures/pralouvet-1850/` : la station de référence de la page de revue et des tests du style.

Un changement de ces fichiers se demande dans le rapport de fin.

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
  npm --prefix design test'`, ou la même chose avec `style` ;
- avant la PR : `projet run --copy <id> 'cargo xtask verify'`, puis
  `projet run --copy <id> 'git add -N . && cargo xtask verify --mutants'`.

`verify` rejoue `.github/workflows/design.yml` : `design-npm`, `design-tests`, `design-dist`,
`design-audit`, et avec `--mutants`, `design-mutation`. Il rejoue aussi
`.github/workflows/style.yml`, avec les mêmes étapes pour `style/` (`style-npm`,
`style-tests`…).

`design-mutation` (`npm --prefix design run test:mutation`, soit `mutate-diff.mjs`) mute seulement
les lignes que la branche change dans les modules de la racine de `design/` : quelques minutes.
- La base du diff est la base commune de `HEAD` et de la branche où la PR sera fusionnée, en
  CI ; ailleurs, d'`origin/main`. Dans Coder, une branche empilée mute donc aussi les lignes de
  sa base.
- Stryker ne teste que les mutants contenus en entier dans les lignes changées : une
  instruction de plusieurs lignes dont une seule change n'est pas mutée, et des lignes
  seulement retirées ne mutent rien. Sans ligne de module changée (des tests, la config de
  Stryker, `package.json`, `tokens.json`), l'étape ne lance pas Stryker.
- Chaque mutant relance toute la suite : 2,2 s par mutant sur le runner de la CI. Le job a 20
  minutes, soit environ 500 mutants. S'il les dépasse, coupe la PR, un module à la fois ; ne
  monte pas le délai.
- Sa ligne donne le nombre de mutants testés, `PASS design-mutation (12 mutants tested)` ;
  `(0 mutants tested)` quand les lignes changées ne portent aucun mutant ; `(nothing to
  mutate)` sans ligne de module changée.
- La mutation complète du couloir, `npm --prefix design run test:mutation:full`, prend 52
  minutes : la nightly la lance chaque nuit (`nightly.yml`), ne la lance pas pour une PR.
  Un mutant qu'elle trouve se tue par un test ou se justifie à côté du code, comme les autres.

## Tests

- Les tests vont dans `tests/`, un fichier par sujet, et tournent sous `node --test`.
- Les valeurs attendues viennent d'une source citée (Sharma, Machado, WCAG) ou d'un calcul
  donné en commentaire, jamais d'une sortie du code.
- Stryker mute le JavaScript de la racine de `design/` et de `style/` (`stryker.config.mjs` de
  chacun) : les lignes changées pour `design/`, tout pour `style/`. `mutate-diff.mjs` choisit les
  mêmes fichiers que `stryker.config.mjs`, et un test les compare. Un autre lance le vrai
  Stryker sur un module de six lignes (`tests/stryker-contract.test.mjs`) : il prouve qu'une
  plage `fichier:début-fin` mute ses lignes, bornes comprises, et rien d'autre.
  Chaque mutant manqué est tué par un test, ou justifié à côté du code : `// Stryker disable
  next-line <mutateur>: <raison>`, avec la catégorie (équivalent…) et le risque résiduel. Jamais
  dans `docs/verification.md`, qui est à l'orchestrateur.
