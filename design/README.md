# Design

Le couloir design possède ce dossier et `style/` ([CLAUDE.md](../CLAUDE.md)).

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
