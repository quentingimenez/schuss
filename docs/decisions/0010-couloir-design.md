# 0010 : l'ouverture du couloir design

- Date : 16 décembre 2026
- Statut : accepté

## Contexte

L'identité est décidée ([décision 0001](0001-identite-deux-themes.md),
[identité](../identite.md)) : deux thèmes, Givre et Poudreuse, chacun en clair et en sombre, les
couleurs des pistes, l'orange des secours, Archivo et des chiffres propres à Schuss. Les apps la
lisent dans `design/dist/`, un contrat ([agents](../agents.md)). Sa PR d'ouverture
([décision 0006](0006-ouverture-des-couloirs.md)) pose les jetons, leur génération, le test de
contraste et leurs étapes de CI, avant la vague 1.

## Choix

**Des jetons DTCG, générés par Style Dictionary 5.8.0.** `design/tokens.json` suit le format
du W3C Design Tokens Community Group (`$value`, `$type`, alias `{…}`). Style Dictionary 5.8.0,
la dernière version stable, le lit nativement ; la 5 demande Node 22, et le dépôt est sur Node
24. Ses alertes npm (glob et minimatch, qs par Stryker) sont fermées par des `overrides`
gardés par un test. La génération passe par `formatPlatform`, en mémoire : la même fonction
écrit `dist/` et le compare, sans jamais l'écraser pendant la vérification. Ses formats sont
ceux du couloir (`build.mjs`), pour une sortie stable : ni date, ni chemin absolu, l'ordre de
`tokens.json`.

**Ce que `dist/` donne.**
- `schuss-theme.css` : chaque palette pose les mêmes variables `--schuss-*`. Givre par défaut,
  Poudreuse par `data-theme="poudreuse"` sur la racine ; le sombre suit `prefers-color-scheme`,
  et `data-scheme="light"` ou `"dark"` le force. Chaque palette pose aussi `color-scheme`, pour
  les contrôles et les barres de défilement du navigateur.
- `SchussTokens.swift` (SwiftUI) et `SchussTokens.kt` (Compose, paquet
  `io.github.quentingimenez.schuss.design`, sous l'identifiant de l'app choisi par l'utilisateur
  le 16 décembre 2026) : une structure de palette `SchussPalette`, publique avec son init en
  Swift, et ses quatre valeurs dans `SchussTokens`. Le nom laisse `SchussTheme` à
  la fonction de thème de chaque app, comme `MaterialTheme` en Compose.
- Les couleurs des pistes, des secours et du bandeau sont dans chaque palette, en clair ou en
  sombre, pour qu'une app n'ait qu'une palette à choisir.

**Le test de contraste est du code du couloir, testé.** `design/color.mjs` porte le calcul du
contrôle de `directions.html`, sans l'importer : contraste WCAG 2, CIELAB D65, CIEDE2000
(Sharma, Wu et Dalal 2005, contrôlé sur leurs 34 paires) et simulation du daltonisme (Machado,
Oliveira et Fernandes 2009, sévérité 1,0, sur le sRGB linéaire). `design/checks.json` donne les
paires de la planche par référence aux jetons, avec leur niveau (AA 4,5, AAA 7, graphique 3),
et l'écart minimal ΔE00 de 20 entre l'accent et chaque piste, en vision normale, deutéranopie,
protanopie et tritanopie. Une référence à un jeton absent fait échouer le test.

**Le liseré de la piste noire en sombre : #848B94.** En sombre, la piste noire se voit par son
liseré, et la planche mesurait l'accent contre la noire seule (#0A0B0D). Le liseré proposé,
#D9DEE3, se confondait avec les deux accents sombres en daltonisme : ΔE00 3,89 contre Givre en
deutéranopie, 12,4 au mieux contre Poudreuse. `checks.json` mesure donc aussi l'accent contre
ce liseré, en sombre seulement (une paire ΔE accepte `schemes`, comme une paire de contraste).
L'utilisateur a choisi #848B94 le 16 décembre 2026, commun aux deux thèmes ; le liseré clair ne
change pas. Mesures : ΔE00 minimal sur les quatre visions 21,5 contre l'accent Givre et 23,0
contre l'accent Poudreuse ; contraste 5,63 et 5,73 sur le fond de carte, 3,91 et 4,23 sur le
relief éclairé, 5,72 entre la noire et son liseré. `directions.html` reste tel quel : c'est la
trace de la proposition.

**La CI.** `.github/workflows/design.yml` tourne sur les PR qui touchent `design/`, l'audit
npm ou le workflow, et sur `main`. `cargo xtask verify` en rejoue les commandes : `design-npm`,
`design-tests`, `design-dist`, `design-audit` (`scripts/ci/npm-audit.mjs design`, le même audit
sur `design/package-lock.json`, avec `scripts/ci/npm-audit-allow-design.json`), et avec
`--mutants`, `design-mutation` (Stryker sur les lignes changées des modules de `design/`, sur
une PR seulement, depuis #58 ; avant, sur tout le JavaScript du couloir). La mutation complète
tourne chaque nuit, dans le job `night design mutation` de `nightly.yml`, que `verify` ne
rejoue pas. Un workflow ne peut pas changer de dossier : chaque commande part de la racine,
avec `npm --prefix design`.

**La règle du contrat.** Le couloir design change `tokens.json` et régénère `dist/` dans sa
propre PR ; une PR qui change `dist/` le signale dans son rapport comme un changement de
contrat. Renommer ou retirer un jeton demande une note de décision : les apps le lisent.

## Pas encore

L'échelle typographique, les espacements, les rayons, le logo, les icônes et la police des
chiffres elle-même viennent à la vague 1. `design/dist/` ne nomme pour l'instant que la
famille de chiffres, « Schuss Mono ».
