# Design

Le couloir design possède ce dossier et `style/` ([CLAUDE.md](CLAUDE.md)).

## Les jetons

[`tokens.json`](tokens.json) donne les jetons décidés (DTCG). [`dist/`](dist/) en est la
génération, que les apps lisent : ne l'édite jamais, régénère-le (`npm --prefix design run
build`). Chaque palette, Givre ou Poudreuse, en clair ou en sombre, a les mêmes rôles :
- les surfaces et les textes : `bg`, `card`, `text`, `text2`, `line` ;
- l'accent et ce qui s'écrit dessus : `accent`, `onAccent`, `pill`, `onPill`, `banner2` ;
- la carte : `mapBase`, `mapLo`, `mapHi`, `contour`, `contourIdx`, `label`, `halo`, `clabel`,
  `lift`, `poiBg`, `poiFg` ;
- les pistes (`runGreen`, `runBlue`, `runRed`, `runBlack`), leur liseré (`runCasing`, et
  `runCasingBlack` autour d'une noire), les secours (`sosBg`, `sosText`) et le bandeau
  (`bannerBg`, `bannerText`).

Sur le web, `schuss-theme.css` pose ces rôles en variables `--schuss-*` (`--schuss-on-accent`…).
Givre par défaut ; `data-theme="poudreuse"` sur la racine choisit Poudreuse. Le sombre suit
`prefers-color-scheme`, et `data-scheme="light"` ou `"dark"` le force. SwiftUI et Compose
reçoivent une palette par thème et par mode (`SchussTokens.givreLight`…). Un changement de
`dist/` est un changement de contrat ([décision 0010](../docs/decisions/0010-couloir-design.md)).

Le test de contraste ([`checks.json`](checks.json)) mesure chaque paire de la planche dans les
quatre palettes, et l'écart entre l'accent et chaque piste en daltonisme simulé.

## Les planches

- [`directions.html`](directions.html) : les trois directions d'identité proposées au cadrage.
- [`chiffres.html`](chiffres.html) : le choix des chiffres et du 8 rééquilibré.

Les choix faits sur ces planches sont dans la
[décision 0001](../docs/decisions/0001-identite-deux-themes.md). Ouvre-les par le serveur local
(configuration `design-board` de `.claude/launch.json`) : les polices viennent de Google Fonts et
ne se chargent pas depuis un fichier.

## Les polices intégrées

`chiffres.html` intègre, en base64, de petits extraits de polices sous
[SIL Open Font License 1.1](OFL.txt) :
- des chiffres d'Atkinson Hyperlegible Mono, tels quels ou retouchés ;
- le 8 d'Intel One Mono, sous le nom « Schuss Eight A3 » (le nom « Intel » est réservé et n'est
  pas utilisé) ;
- le 8 d'Azeret Mono, sous le nom « Schuss Eight A4 ».

Les extraits retouchés portent un nom propre à Schuss et gardent les copyrights d'origine dans
leur table de noms. Les autres polices des planches sont chargées depuis Google Fonts, pas
redistribuées.
