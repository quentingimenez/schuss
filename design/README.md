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
  (`bannerBg`, `bannerText`) ;
- le jaune du niveau freeride (`runFreeride`,
  [décision 0019](../docs/decisions/0019-jaune-du-freeride.md)), qui a sa règle. En clair, il est
  toujours cerné de son contour d'encre (`runBlack`), jamais peint seul sur un fond : sur le fond,
  les cartes, la carte et son relief, il ne contraste que de 1,01 à 1,63. En sombre, il se pose
  seul, et le test le mesure sur chacun de ces fonds.

Sur le web, `schuss-theme.css` pose ces rôles en variables `--schuss-*` (`--schuss-on-accent`…).
Givre par défaut ; `data-theme="poudreuse"` sur la racine choisit Poudreuse. Le sombre suit
`prefers-color-scheme`, et `data-scheme="light"` ou `"dark"` le force. SwiftUI et Compose
reçoivent une palette par thème et par mode (`SchussTokens.givreLight`…). Un changement de
`dist/` est un changement de contrat ([décision 0010](../docs/decisions/0010-couloir-design.md)).

Le test de contraste ([`checks.json`](checks.json), mesuré par [`gate.mjs`](gate.mjs)) passe
dans les quatre palettes :
- le contraste de chaque paire de la planche, à son niveau WCAG ;
- les pictogrammes de niveau sur le fond et les cartes, à 3:1 (WCAG 1.4.11) : le vert, le bleu
  et le rouge ; le noir en clair, qui sert aussi de contour au jaune ; en sombre, le liseré gris
  `runCasingBlack` autour du noir, et le jaune seul, sur la carte et son relief aussi ;
- l'écart ΔE00 d'au moins 20 entre l'accent et chaque couleur de piste, en vision normale et
  dans trois daltonismes simulés ;
- la garde du SOS : l'orange reste à 15 au moins de chaque couleur de niveau, et en sombre du
  liseré gris des noirs, en vision normale seulement (décision 0019) ;
- une seule exception, nommée dans `checks.json` : l'accent de Poudreuse face au jaune du
  freeride, en tritanopie seulement, tenu à 15 au lieu de 20 (décision 0019).

La porte borne elle-même les exceptions. Elle refuse une exception sans raison ni décision, pour
une paire qui n'est pas un écart, dans un thème ou une vision que sa paire ne mesure pas, avec un
plancher qui n'est pas un nombre au-dessus de 0 et sous celui qu'elle abaisse, ou qui ne couvre,
dans l'un de ses thèmes et l'une de ses visions, aucune mesure sous ce plancher (périmée, morte
ou trop large). Elle refuse aussi deux paires de même nom.

Les mêmes fichiers donnent les constantes de mise en page, les mêmes sur chaque plateforme :
- les polices `font` : Archivo pour le texte ; pour les chiffres, Schuss Mono, la police de la
  décision 0001 (Atkinson Hyperlegible Mono au 8 de la variante A2), pas encore construite, puis
  Atkinson Hyperlegible Mono en attendant (toutes sous SIL Open Font License 1.1). Le web reçoit
  la liste entière, les polices de l'appareil en dernier (`ui-monospace` pour les chiffres) ; les
  apps embarquent les polices et nomment la première ;
- l'échelle de texte `type` : douze rôles (`display`, `title`, `figure`, `heading`,
  `headline`, `button`, `body`, `bodyFigure`, `callout`, `label`, `caption`, `mapLabel`),
  chacun avec sa famille, sa taille, son interligne, sa graisse, sa largeur (l'axe `wdth`
  d'Archivo), son approche en em et ses chiffres. La taille suit le réglage de texte de chaque
  plateforme : en rem sur le web (16 px le rem), avec un style de Dynamic Type sur iOS
  (`relativeTo`), en sp sur Android. Les rôles de chiffres (`display`, `figure`, `bodyFigure`)
  ont des chiffres tabulaires, qui gardent leur largeur quand ils changent :
  `font-variant-numeric: tabular-nums`, `.monospacedDigit()`, `fontFeatureSettings = "tnum"`.
  En CSS, sept variables par rôle (`--schuss-type-title-size`…) ; en Swift et en Kotlin, un
  `SchussTextStyle` (`typeTitle`…) ;
- les espacements `space` (`xs` 4 à `xxxxl` 48), les rayons `radius` (`xs` 4 à `xl` 30, et
  `pill`), et la cible tactile `touchTarget` de 56.

## Le logo, les icônes et les pictogrammes

[`marks.mjs`](marks.mjs) les génère dans `dist/` avec les jetons, à la même commande. Les choix
du 16 décembre ([décision 0018](../docs/decisions/0018-pictogrammes-de-la-carte.md)) : le logo de
Poudreuse avec le mot en Archivo 800, largeur 75 (la police des titres de Givre), et les icônes
d'app aux couleurs de Givre, le thème par défaut.
- `logo/` : le S pointillé et « Schuss », dans chaque palette et en `currentColor`
  (`schuss_mono.svg`), puis le monogramme seul. Le mot est en contours : le logo ne dépend
  d'aucune police installée. À 32 px et moins, le petit monogramme (`monogram_small_…`) : le
  même tracé en perles qui se touchent et un anneau plus épais, chaque trait large d'un pixel au
  moins à 16 px, là où les points du grand se fondent ;
- `icons/` : iOS, un catalogue Xcode avec les variantes claire, sombre et teintée en 1024 px.
  Android, l'icône adaptative, avec ses calques avant et monochrome dans chaque densité. Le web,
  `favicon.svg` et `favicon.ico` (au petit monogramme en 16 et 32 px), les icônes PWA (192, 512,
  masquable) et `apple-touch-icon.png`. SideStore, l'icône de la source ;
- `pictograms/` : un par type de remontée (`lift_…`) et de lieu (`place_…`) du paquet, dessinés
  dans [`pictograms/`](pictograms/) sur une grille de 24, en `currentColor` : chaque app les
  peint à sa couleur. Puis un par niveau de piste, en clair et en sombre (`run_…_light`,
  `run_…_dark`) : un rond vert, un carré bleu, un triangle rouge, un losange noir, deux losanges
  (expert), deux losanges et un point d'exclamation (extrême), un losange jaune cerné de noir
  avec la trace d'un skieur (freeride), dessinés comme sur la planche choisie le 17 décembre
  ([`tests/board/`](tests/board/)). En sombre, chaque forme noire, point d'exclamation compris,
  porte le liseré gris de la carte en trait de 2,06 sur son bord. Le niveau de chaque difficulté,
  selon la convention de la station, est dans [`contracts/README.md`](../contracts/README.md) ;
  `null` n'a pas de pictogramme.

Les pictogrammes dessinent l'objet lui-même, vu de côté
([décision 0018](../docs/decisions/0018-pictogrammes-de-la-carte.md)) : l'utilisateur a choisi
chacun sur des planches côte à côte, les 16 et 17 décembre.

Le rendu en PNG passe par resvg en WebAssembly : les mêmes octets sur chaque machine. Les tests
vérifient la taille et le format de chaque fichier, les zones sûres des icônes masquées et le
contraste de chaque marque sur ses fonds dans les quatre palettes. Pour les pictogrammes, ils
refusent deux remontées ou lieux trop proches à 24 et 16 px (un cinquième de l'encre au moins
diffère), et tout trait hors de la grille de 24. Chaque niveau est comparé pixel pour pixel au
dessin de la planche, qui fait foi : en sombre, le liseré des losanges de l'extrême y dépasse la
grille de 0,43 de chaque côté, et la grille le coupe. [`review.html`](review.html)
les montre côte à côte dans les quatre palettes (par le serveur local, comme les planches).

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

Le mot du logo est dessiné avec les contours d'Archivo (Omnibus-Type, SIL Open Font License
1.1), lus dans le paquet `@fontsource-variable/archivo` : c'est une image, pas une police
redistribuée.
