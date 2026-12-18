// The themes generated from tokens.json (build.mjs): what each platform gets, that the build is
// deterministic, and that `--check` finds a dist/ that is not what the build writes.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, sep } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const { DIST, main, outputs } = await import('../build.mjs');
const { resolve } = await import('../gate.mjs');
const { ASSETS } = await import('./expected.mjs');

const BUILD = fileURLToPath(new URL('../build.mjs', import.meta.url));
const DESIGN = fileURLToPath(new URL('..', import.meta.url));
const TOKENS = JSON.parse(readFileSync(new URL('../tokens.json', import.meta.url), 'utf8'));
const FILES = ['schuss-theme.css', 'SchussTokens.swift', 'SchussTokens.kt'];
const temporary = () => mkdtempSync(join(tmpdir(), 'schuss-design-'));
const capital = (word) => word[0].toUpperCase() + word.slice(1);
// What the build makes of tokens.json, made once for every test that reads it.
const BUILT = await outputs(TOKENS);
// Every file of dist/, in the order of the build: the themes, then the marks (expected.mjs).
const ALL = [...FILES, ...ASSETS.map(([name]) => name)];
const listed = (dir) => readdirSync(dir, { recursive: true }).filter((name) => statSync(join(dir, name)).isFile()).map((name) => name.split(sep).join('/'));

// The colours of a palette in tokens.json, name → hex, in order: those of the theme in the scheme,
// then the runs and the rescue of the scheme, then the banner.
function palette(theme, scheme) {
  const own = (group) => Object.keys(group).filter((key) => !key.startsWith('$'));
  const { color } = TOKENS;
  const paths = [
    ...own(color[theme][scheme]).map((key) => [key, `${theme}.${scheme}.${key}`]),
    ...['run', 'sos'].flatMap((group) => own(color[group][scheme]).map((key) => [group + capital(key), `${group}.${scheme}.${key}`])),
    ...own(color.banner).map((key) => [`banner${capital(key)}`, `banner.${key}`]),
  ];
  return paths.map(([name, path]) => [name, resolve(TOKENS, `{color.${path}}`)]);
}

// The rules of a style sheet, in order: the media condition of each, its selector and its
// declarations. Fails on anything else, so that a rule this reader skips cannot hide.
function rules(sheet) {
  const syntax = /(@media [^{]+)\{|([^{}@]+)\{([^{}]*)\}|\}/g;
  const text = sheet.replace(/\/\*[\s\S]*?\*\//g, '');
  assert.equal(text.replace(syntax, '').trim(), '');
  const found = [];
  let media = null;
  for (const [, at, selector, body] of text.matchAll(syntax)) {
    if (at !== undefined) media = at.trim();
    else if (selector === undefined) media = null;
    else {
      const declarations = body.split(';').map((line) => line.trim()).filter(Boolean);
      found.push({ media, selector: selector.trim(), declarations: declarations.map((line) => line.split(/:\s*/, 2)) });
    }
  }
  return found;
}

// The specificity of `selector` on a root element with `attributes`, or -1 if it does not match.
// :root, [a="v"] and :not([a="v"]) each weigh one pseudo-class or attribute.
function specificity(selector, attributes) {
  const parts = /:root|:not\(\[([a-z-]+)="([^"]*)"\]\)|\[([a-z-]+)="([^"]*)"\]/g;
  assert.equal(selector.replace(parts, ''), '', selector);
  assert.match(selector, /^:root/);
  let weight = 0;
  for (const [, not, notValue, name, value] of selector.matchAll(parts)) {
    if (not !== undefined && attributes[not] === notValue) return -1;
    if (name !== undefined && attributes[name] !== value) return -1;
    weight += 1;
  }
  return weight;
}

// The value of each property on the root element, by the cascade: the most specific rule wins,
// and the last one among equals.
function cascade(sheet, device, attributes) {
  const winners = new Map();
  for (const { media, selector, declarations } of sheet) {
    if (media !== null) assert.equal(media, '@media (prefers-color-scheme: dark)');
    if (media !== null && device !== 'dark') continue;
    const weight = specificity(selector, attributes);
    if (weight < 0) continue;
    for (const [property, value] of declarations) {
      if (!winners.has(property) || weight >= winners.get(property)[0]) winners.set(property, [weight, value]);
    }
  }
  return new Map([...winners].map(([property, [, value]]) => [property, value]));
}

// Runs `main` and returns its exit code and what it printed.
async function run(args) {
  const out = [];
  const code = await main(args, { log: (line) => out.push(line), error: (line) => out.push(`error: ${line}`) });
  return { code, out };
}

test('importing the build writes and checks nothing', () => {
  assert.equal(process.exitCode, undefined);
});

test('the build writes the theme of the web, of SwiftUI and of Compose', async () => {
  assert.deepEqual([...BUILT.keys()], FILES);
});

test('two builds from scratch give the same bytes, with no path of this machine and no date', async () => {
  const [first, second] = [temporary(), temporary()];
  for (const dir of [first, second]) assert.deepEqual(await run([dir]), { code: 0, out: [`wrote ${dir}`] });
  assert.deepEqual(listed(first).sort(), [...ALL].sort());
  assert.deepEqual(listed(second).sort(), [...ALL].sort());
  for (const name of ALL) {
    const bytes = readFileSync(join(first, name));
    assert.ok(readFileSync(join(second, name)).equals(bytes), name);
    if (/\.(png|ico)$/.test(name)) continue;
    const text = bytes.toString('utf8');
    assert.ok(!text.includes(DESIGN) && !text.includes(tmpdir()), name);
    assert.doesNotMatch(text, /\b(19|20)\d\d-\d\d-\d\d|GMT|UTC/, name);
  }
});

test('the web theme: Givre by default, Poudreuse by data-theme, dark by the device or by data-scheme', async () => {
  const css = BUILT.get('schuss-theme.css');
  // The structure of the file, with one colour per palette.
  const skeleton = css.split('\n').filter((line) => !/^\s+--schuss-(?!accent:|font|touch)/.test(line));
  assert.deepEqual(skeleton, [
    '/* Generated by design/build.mjs from design/tokens.json: do not edit. */',
    '/* Givre by default, Poudreuse with data-theme="poudreuse" on the root element. The scheme',
    '   follows the device, or data-scheme="light" or "dark" on the root element. */',
    '',
    ':root {',
    '  --schuss-font-text: "Archivo", system-ui, sans-serif;',
    '  --schuss-font-digits: "Schuss Mono", "Atkinson Hyperlegible Mono", ui-monospace, monospace;',
    '  --schuss-touch-target: 56px;',
    '}',
    '',
    ':root {',
    '  color-scheme: light;',
    '  --schuss-accent: #00d2ba;',
    '}',
    '',
    ':root[data-theme="poudreuse"] {',
    '  color-scheme: light;',
    '  --schuss-accent: #cba6ff;',
    '}',
    '',
    '@media (prefers-color-scheme: dark) {',
    '  :root:not([data-scheme="light"]) {',
    '    color-scheme: dark;',
    '    --schuss-accent: #4df5e2;',
    '  }',
    '',
    '  :root[data-theme="poudreuse"]:not([data-scheme="light"]) {',
    '    color-scheme: dark;',
    '    --schuss-accent: #e0c8ff;',
    '  }',
    '}',
    '',
    ':root[data-scheme="dark"] {',
    '  color-scheme: dark;',
    '  --schuss-accent: #4df5e2;',
    '}',
    '',
    ':root[data-theme="poudreuse"][data-scheme="dark"] {',
    '  color-scheme: dark;',
    '  --schuss-accent: #e0c8ff;',
    '}',
    '',
  ]);
  // Each palette sets all 32 colours: its 21, and the 11 run, rescue and banner colours of its
  // scheme, the yellow of the freeride level among them.
  const blocks = css.split('{').slice(2).map((block) => block.split('\n').filter((line) => line.includes('--schuss-')));
  assert.deepEqual(blocks.map((lines) => lines.length), [32, 32, 0, 32, 32, 32, 32]);
  assert.ok(blocks[1].includes('  --schuss-run-casing-black: #ffffff;'));
  assert.ok(blocks[3].includes('    --schuss-run-casing-black: #848b94;'));
  assert.ok(blocks[1].includes('  --schuss-run-freeride: #f5c518;'));
  assert.ok(blocks[3].includes('    --schuss-run-freeride: #ffd23f;'));
  assert.ok(blocks[5].includes('  --schuss-on-accent: #00201c;'));
  assert.ok(blocks[6].includes('  --schuss-sos-text: #000000;'));
});

test('the web theme gives the root the palette of its theme and scheme, in all 32 cases', async () => {
  const sheet = rules(BUILT.get('schuss-theme.css'));
  const kebab = (name) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
  let cases = 0;
  for (const device of ['light', 'dark']) {
    for (const theme of [undefined, 'givre', 'poudreuse', 'heureRose']) {
      for (const scheme of [undefined, 'light', 'dark', 'auto']) {
        // The type scale, the spacing and the radii are pinned by a test of their own.
        const all = cascade(sheet, device, { 'data-theme': theme, 'data-scheme': scheme });
        const values = new Map([...all].filter(([property]) => !/^--schuss-(type|space|radius)-/.test(property)));
        // Givre unless data-theme is poudreuse; the scheme of data-scheme, or else of the device.
        const own = palette(theme === 'poudreuse' ? 'poudreuse' : 'givre', ['light', 'dark'].includes(scheme) ? scheme : device);
        const expected = [
          ['--schuss-font-text', '"Archivo", system-ui, sans-serif'],
          ['--schuss-font-digits', '"Schuss Mono", "Atkinson Hyperlegible Mono", ui-monospace, monospace'],
          ['--schuss-touch-target', '56px'],
          ['color-scheme', ['light', 'dark'].includes(scheme) ? scheme : device],
          ...own.map(([name, hex]) => [`--schuss-${kebab(name)}`, hex.toLowerCase()]),
        ];
        assert.deepEqual(values, new Map(expected), `device ${device}, data-theme ${theme}, data-scheme ${scheme}`);
        cases += 1;
      }
    }
  }
  assert.equal(cases, 32);
});

test('every colour of every palette is in SwiftUI and Compose, with its value in tokens.json', async () => {
  const files = BUILT;
  const channels = (hex) => [1, 3, 5].map((at) => (Number.parseInt(hex.slice(at, at + 2), 16) / 255).toFixed(3));
  const platforms = [
    // Swift takes no comma after the last argument.
    [files.get('SchussTokens.swift'), '    public static let ', /^ {8}(\w+): (.+?),?$/, (hex) => {
      const [red, green, blue] = channels(hex);
      return `Color(red: ${red}, green: ${green}, blue: ${blue}, opacity: 1)`;
    }],
    [files.get('SchussTokens.kt'), '    val ', /^ {8}(\w+) = (.+),$/, (hex) => `Color(0xff${hex.slice(1).toLowerCase()})`],
  ];
  let values = 0;
  for (const [text, start, field, write] of platforms) {
    for (const theme of ['givre', 'poudreuse']) {
      for (const scheme of ['light', 'dark']) {
        const from = text.indexOf(`\n${start}${theme}${capital(scheme)} = SchussPalette(\n`);
        assert.notEqual(from, -1, `${theme} ${scheme}`);
        const lines = text.slice(from, text.indexOf('\n    )\n', from)).split('\n').slice(2);
        const found = lines.map((line) => (field.exec(line) ?? [line, 'not a field']).slice(1));
        const expected = palette(theme, scheme);
        assert.equal(expected.length, 32);
        assert.deepEqual(found, expected.map(([name, hex]) => [name, write(hex)]), `${theme} ${scheme}`);
        values += found.length;
      }
    }
  }
  assert.equal(values, 2 * 128);
});

test('each palette of SwiftUI and Compose takes its own colours and those of its scheme', async () => {
  const files = BUILT;
  const swift = files.get('SchussTokens.swift');
  const kotlin = files.get('SchussTokens.kt');
  // Every palette, from its first line to the line after its last colour.
  const palettes = (text, start, end) =>
    ['givreLight', 'givreDark', 'poudreuseLight', 'poudreuseDark'].map((name) => {
      const from = text.indexOf(`${start}${name} = SchussPalette(`);
      return text.slice(from, text.indexOf(end, from));
    });
  const white = ['Color(red: 1.000, green: 1.000, blue: 1.000, opacity: 1)', 'Color(0xffffffff)'];
  // #848B94: 132/255 = 0.518, 139/255 = 0.545, 148/255 = 0.580.
  const casing = ['Color(red: 0.518, green: 0.545, blue: 0.580, opacity: 1)', 'Color(0xff848b94)'];
  const expected = [
    [['Color(red: 0.000, green: 0.824, blue: 0.729, opacity: 1)', 'Color(0xff00d2ba)'], white],
    [['Color(red: 0.302, green: 0.961, blue: 0.886, opacity: 1)', 'Color(0xff4df5e2)'], casing],
    [['Color(red: 0.796, green: 0.651, blue: 1.000, opacity: 1)', 'Color(0xffcba6ff)'], white],
    [['Color(red: 0.878, green: 0.784, blue: 1.000, opacity: 1)', 'Color(0xffe0c8ff)'], casing],
  ];
  for (const [platform, [text, start, end, line]] of [
    [0, [swift, '    public static let ', '\n    )\n', (name, value) => `        ${name}: ${value},`]],
    [1, [kotlin, '    val ', '\n    )\n', (name, value) => `        ${name} = ${value},`]],
  ]) {
    for (const [index, palette] of palettes(text, start, end).entries()) {
      const [accent, casingBlack] = expected[index];
      assert.ok(palette.includes(`\n${line('accent', accent[platform])}\n`), palette);
      assert.ok(palette.includes(`\n${line('runCasingBlack', casingBlack[platform])}\n`), palette);
      assert.equal(palette.split('\n').filter((row) => row.startsWith('        ')).length, 32, palette);
    }
  }
  assert.match(swift, /\npublic struct SchussPalette: Sendable \{\n {4}public let bg: Color\n/);
  assert.match(swift, /\n {4}public let bannerText: Color\n\n {4}public init\(\n/);
  assert.match(kotlin, /\ndata class SchussPalette\(\n {4}val bg: Color,\n/);
  assert.match(kotlin, /\n {4}val bannerText: Color,\n\)\n/);
});

test('the apps name the tokens SchussTokens, apart from the theme of their own interface', async () => {
  // A Compose app calls its theme function SchussTheme, as MaterialTheme; the generated tokens
  // keep the same name on both platforms, and each file is named after what it declares.
  const files = BUILT;
  assert.ok(files.get('SchussTokens.swift').includes('\n/// The tokens of the identity. Givre is the default theme.\npublic enum SchussTokens {\n'));
  assert.ok(files.get('SchussTokens.kt').includes('\n/** The tokens of the identity. Givre is the default theme. */\nobject SchussTokens {\n'));
  for (const text of files.values()) assert.doesNotMatch(text, /SchussTheme/);
});

test('the Compose tokens are in the package of the app, under its identifier', async () => {
  // The identifier of the app on iOS and Android, chosen by the user on 16 December 2026
  // (docs/cadrage.md).
  const kotlin = BUILT.get('SchussTokens.kt');
  const lines = kotlin.split('\n');
  assert.deepEqual(lines.slice(1, 4), ['', 'package io.github.quentingimenez.schuss.design', '']);
  assert.equal(lines.filter((line) => line.startsWith('package ')).length, 1);
});

test('a SwiftUI app can make a palette of its own: SchussPalette has a public init', async () => {
  // The memberwise init of a public struct is internal to its module.
  const swift = BUILT.get('SchussTokens.swift');
  const names = palette('givre', 'light').map(([name]) => name);
  const init = [
    '    public init(',
    names.map((name) => `        ${name}: Color`).join(',\n'),
    '    ) {',
    ...names.map((name) => `        self.${name} = ${name}`),
    '    }',
  ].join('\n');
  assert.ok(swift.includes(`\n    public let bannerText: Color\n\n${init}\n}\n`), swift);
});

test('the fonts and the touch target are constants of every platform', async () => {
  // Decision 0001: Archivo for the text; for the figures, Schuss Mono, Atkinson Hyperlegible Mono
  // with the 8 of variant A2, not built yet, and Atkinson Hyperlegible Mono until it is; all under
  // the SIL Open Font License 1.1. The apps carry the fonts and name the first; the web falls back
  // on the next ones, then on the fonts of the device, a monospace one for the figures.
  const files = BUILT;
  const constants = {
    'schuss-theme.css': [
      '  --schuss-font-text: "Archivo", system-ui, sans-serif;',
      '  --schuss-font-digits: "Schuss Mono", "Atkinson Hyperlegible Mono", ui-monospace, monospace;',
      '  --schuss-touch-target: 56px;',
    ],
    'SchussTokens.swift': [
      '    public static let fontText = "Archivo"',
      '    public static let fontDigits = "Schuss Mono"',
      '    public static let touchTarget: CGFloat = 56',
    ],
    'SchussTokens.kt': ['    val fontText = "Archivo"', '    val fontDigits = "Schuss Mono"', '    val touchTarget = 56.dp'],
  };
  for (const [name, lines] of Object.entries(constants)) {
    const text = files.get(name);
    for (const line of lines) assert.ok(text.includes(`\n${line}\n`), `${name}: ${line}`);
  }
});

test('the Swift and Kotlin files say they are generated, import what they use, and declare, close and document each type', async () => {
  const files = await outputs(TOKENS);
  const swift = files.get('SchussTokens.swift');
  const kotlin = files.get('SchussTokens.kt');
  for (const text of [swift, kotlin]) {
    assert.ok(text.startsWith('// Generated by design/build.mjs from design/tokens.json: do not edit.\n\n'));
    // Each line is blank, a comment, an import, a line that opens or closes a block, or a
    // declaration, an argument or an assignment: nothing that a compiler would refuse.
    const code = /^(|\/\/.*|\/\*\* .* \*\/|(import|package) [\w.]+| *(public |static |data |class |struct |enum |object |let |val |self\.)*\w+( *[:=] .+)?( ?\{|\(|,)?| *[)}]( \{)?)$/;
    for (const line of text.split('\n')) assert.match(line, code);
    const bare = text.replace(/\/\/.*|\/\*\*.*\*\/|"[^"]*"/g, '');
    for (const [open, close] of [['{', '}'], ['(', ')']]) assert.equal(bare.split(open).length, bare.split(close).length, open);
  }
  // Color, CGFloat and Font come from SwiftUI; each name of Compose, from its package.
  assert.ok(swift.includes('\nimport SwiftUI\n'));
  for (const name of ['graphics.Color', 'text.font.FontWeight', 'unit.TextUnit', 'unit.dp', 'unit.em', 'unit.sp']) {
    assert.ok(kotlin.includes(`\nimport androidx.compose.ui.${name}\n`), name);
    assert.match(kotlin.slice(kotlin.indexOf('\n/**')), new RegExp(`[ .(]${name.split('.').pop()}\\b`), name);
  }
  // Each type has its documentation; that of a text style names each of its fields.
  for (const [text, type, doc] of [[swift, /^public (struct|enum) /, /^\/\/\/ \S/], [kotlin, /^(data class|object) /, /^\/\*\* \S.* \*\/$/]]) {
    const lines = text.split('\n');
    for (const [at, line] of lines.entries()) if (type.test(line)) assert.match(lines[at - 1], doc, line);
  }
  const words = ['its font', 'its size', 'its line height', 'its weight', 'its width', 'its tracking'];
  const docs = (text, end) => text.slice(0, text.indexOf(end)).split('\n\n').pop();
  for (const word of [...words, 'relativeTo', 'monospacedDigit']) assert.ok(docs(swift, '\npublic struct SchussTextStyle').includes(word), word);
  for (const word of [...words, 'fontFeatureSettings']) assert.ok(docs(kotlin, '\ndata class SchussTextStyle').includes(word), word);
  // A text style declares, takes and keeps every argument of its constants; in Kotlin, each value
  // has the type of its field.
  const block = (text, from, end) => text.slice(text.indexOf(from), text.indexOf(end, text.indexOf(from)));
  const style = block(swift, 'public struct SchussTextStyle', '\n}\n');
  const labels = [...swift.matchAll(/ = SchussTextStyle\((.+)\)\n/g)].map(([, list]) => list.split(', ').map((argument) => argument.split(': ')[0]));
  assert.equal(labels.length, 12);
  const fields = [...style.matchAll(/\n {4}public let (\w+): (.+)/g)].map(([, name, type]) => [name, type]);
  for (const names of labels) assert.deepEqual(names, fields.map(([name]) => name));
  assert.deepEqual([...style.matchAll(/\n {8}(\w+): ([^,\n]+)/g)].map(([, name, type]) => [name, type]), fields);
  assert.deepEqual([...style.matchAll(/\n {8}self\.(\w+) = (\w+)(?=\n)/g)].map(([, name, value]) => [name, value]), fields.map(([name]) => [name, name]));
  const types = Object.fromEntries([...block(kotlin, 'data class SchussTextStyle', '\n)\n').matchAll(/\n {4}val (\w+): (.+),/g)].map(([, name, type]) => [name, type]));
  const kind = (value) => [[/^".*"$/, 'String'], [/\.(sp|em)$/, 'TextUnit'], [/^FontWeight\(\d+\)$/, 'FontWeight'], [/^[\d.]+f$/, 'Float']].find(([pattern]) => pattern.test(value))?.[1];
  for (const [, list] of kotlin.matchAll(/ = SchussTextStyle\((.+)\)\n/g)) {
    const values = list.split(', ').map((argument) => argument.split(' = '));
    assert.deepEqual(values.map(([name]) => name), Object.keys(types));
    for (const [name, value] of values) assert.ok(types[name] === kind(value) || types[name] === `${kind(value)}?` || (value === 'null' && types[name].endsWith('?')), `${name} = ${value}`);
  }
});

test('the web quotes every family but a generic one, a keyword in lower case', async () => {
  // A family can begin in lower case and still be a name: iA Writer Quattro. CSS reads a bare
  // keyword as the generic family, so only those stay bare (CSS Fonts 4, generic families).
  const tokens = structuredClone(TOKENS);
  tokens.font.text.$value = ['iA Writer Quattro', 'system ui', 'system-ui', 'sans-serif'];
  const css = (await outputs(tokens)).get('schuss-theme.css');
  assert.ok(css.includes('\n  --schuss-font-text: "iA Writer Quattro", "system ui", system-ui, sans-serif;\n'), css);
});

test('the type scale, the spacing and the radii are constants of every platform', async () => {
  // design/directions.html: the question of a screen in Archivo 800 at width 75 % (Givre), 36 pt
  // with a line height of 1.02 and a tracking of -0.005 em; the names on the map at 11.5 pt; the
  // margin of a screen, 20 pt; the pill, rounded all the way.
  const files = BUILT;
  const css = files.get('schuss-theme.css');
  const root = css.slice(css.indexOf(':root {'), css.indexOf('}'));
  // The sizes of the web are in rem, 16 px each, so that they follow the text size of the browser.
  for (const line of [
    '--schuss-type-title-family: "Archivo", system-ui, sans-serif;',
    '--schuss-type-title-size: 2.25rem;',
    '--schuss-type-title-line-height: 1.02;',
    '--schuss-type-title-weight: 800;',
    '--schuss-type-title-width: 75%;',
    '--schuss-type-title-tracking: -0.005em;',
    '--schuss-type-title-numeric: normal;',
    '--schuss-type-display-family: "Schuss Mono", "Atkinson Hyperlegible Mono", ui-monospace, monospace;',
    '--schuss-type-body-size: 1.0625rem;',
    '--schuss-type-body-figure-size: 1.0625rem;',
    '--schuss-type-body-figure-numeric: tabular-nums;',
    '--schuss-type-label-size: 0.875rem;',
    '--schuss-type-label-weight: 700;',
    '--schuss-type-map-label-size: 0.71875rem;',
    '--schuss-type-figure-tracking: 0em;',
    '--schuss-space-xl: 20px;',
    '--schuss-space-xxxl: 32px;',
    '--schuss-space-xxxxl: 48px;',
    '--schuss-radius-pill: 999px;',
  ]) {
    assert.ok(root.includes(`\n  ${line}\n`), line);
  }
  // Twelve roles of seven properties, eight spaces and six radii.
  const count = (prefix) => root.split('\n').filter((line) => line.startsWith(`  --schuss-${prefix}-`)).length;
  assert.deepEqual([count('type'), count('space'), count('radius')], [84, 8, 6]);
  const roles = ['display', 'title', 'figure', 'heading', 'headline', 'button', 'body', 'body-figure', 'callout', 'label', 'caption', 'map-label'];
  const properties = ['family', 'size', 'line-height', 'weight', 'width', 'tracking', 'numeric'];
  const named = root.split('\n').filter((line) => line.startsWith('  --schuss-type-')).map((line) => line.split(':')[0].trim());
  assert.deepEqual(named, roles.flatMap((role) => properties.map((property) => `--schuss-type-${role}-${property}`)));
  const swift = files.get('SchussTokens.swift');
  for (const line of [
    'public struct SchussTextStyle: Sendable {',
    '    public static let typeTitle = SchussTextStyle(family: "Archivo", size: 36, relativeTo: .largeTitle, lineHeight: 1.02, weight: 800, width: 75, tracking: -0.005, monospacedDigit: false)',
    '    public static let typeBodyFigure = SchussTextStyle(family: "Schuss Mono", size: 17, relativeTo: .body, lineHeight: 1.3, weight: 600, width: 100, tracking: 0, monospacedDigit: true)',
    '    public static let typeMapLabel = SchussTextStyle(family: "Archivo", size: 11.5, relativeTo: .caption2, lineHeight: 1.3, weight: 700, width: 100, tracking: 0, monospacedDigit: false)',
    '    public static let spaceXxxxl: CGFloat = 48',
    '    public static let spaceXl: CGFloat = 20',
    '    public static let radiusPill: CGFloat = 999',
  ]) {
    assert.ok(swift.includes(`\n${line}\n`), line);
  }
  assert.ok(
    swift.includes(
      '\n    public init(\n        family: String,\n        size: CGFloat,\n        relativeTo: Font.TextStyle,\n        lineHeight: CGFloat,\n        weight: Int,\n        width: CGFloat,\n        tracking: CGFloat,\n        monospacedDigit: Bool\n    ) {\n',
    ),
  );
  const kotlin = files.get('SchussTokens.kt');
  for (const line of [
    'import androidx.compose.ui.text.font.FontWeight',
    'import androidx.compose.ui.unit.TextUnit',
    'import androidx.compose.ui.unit.em',
    'import androidx.compose.ui.unit.sp',
    'data class SchussTextStyle(',
    '    val fontFeatureSettings: String?,',
    '    val typeTitle = SchussTextStyle(family = "Archivo", size = 36.sp, lineHeight = 1.02.em, weight = FontWeight(800), width = 75f, tracking = (-0.005).em, fontFeatureSettings = null)',
    '    val typeBodyFigure = SchussTextStyle(family = "Schuss Mono", size = 17.sp, lineHeight = 1.3.em, weight = FontWeight(600), width = 100f, tracking = 0.em, fontFeatureSettings = "tnum")',
    '    val typeMapLabel = SchussTextStyle(family = "Archivo", size = 11.5.sp, lineHeight = 1.3.em, weight = FontWeight(700), width = 100f, tracking = 0.em, fontFeatureSettings = null)',
    '    val spaceXxxxl = 48.dp',
    '    val spaceXl = 20.dp',
    '    val radiusPill = 999.dp',
  ]) {
    assert.ok(kotlin.includes(`\n${line}\n`), line);
  }
  for (const [text, start] of [[swift, '    public static let type'], [kotlin, '    val type']]) {
    assert.equal(text.split('\n').filter((line) => line.startsWith(start)).length, 12);
  }
});

test('every role in the figures font has tabular figures on every platform, and no other role', async () => {
  // A figure that changes (a speed, a time) keeps its width: font-variant-numeric on the web,
  // .monospacedDigit() in SwiftUI, the tnum feature in Compose.
  const files = BUILT;
  const roles = Object.keys(TOKENS.type).filter((key) => !key.startsWith('$'));
  const figures = roles.filter((role) => TOKENS.type[role].$value.fontFamily === '{font.digits}');
  assert.deepEqual(figures, ['display', 'figure', 'bodyFigure']);
  for (const role of roles) {
    const tabular = figures.includes(role);
    const name = `type${capital(role)}`;
    const line = (text, start) => text.split('\n').find((found) => found.startsWith(start));
    assert.ok(files.get('schuss-theme.css').includes(`\n  --schuss-${name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}-numeric: ${tabular ? 'tabular-nums' : 'normal'};\n`), role);
    assert.ok(line(files.get('SchussTokens.swift'), `    public static let ${name} = `).endsWith(`, monospacedDigit: ${tabular})`), role);
    assert.ok(line(files.get('SchussTokens.kt'), `    val ${name} = `).endsWith(`, fontFeatureSettings = ${tabular ? '"tnum"' : 'null'})`), role);
  }
});

test('every role scales with a text style of iOS, a larger role with a style as large or larger', async () => {
  // Apple, Human Interface Guidelines, "Typography", the sizes of iOS at the default (Large) text
  // size: Font.custom(_:size:relativeTo:) scales a role with the style that it names.
  const APPLE = { largeTitle: 34, title: 28, title2: 22, title3: 20, headline: 17, body: 17, callout: 16, subheadline: 15, footnote: 13, caption: 12, caption2: 11 };
  const swift = BUILT.get('SchussTokens.swift');
  const roles = [...swift.matchAll(/\n {4}public static let type\w+ = SchussTextStyle\(family: "[^"]+", size: ([\d.]+), relativeTo: \.(\w+),/g)].map(([, size, style]) => [Number(size), style]);
  assert.equal(roles.length, 12);
  for (const [size, style] of roles) assert.ok(Object.hasOwn(APPLE, style), `${size}: ${style}`);
  for (const [size, style] of roles) {
    for (const [other, otherStyle] of roles) {
      if (size > other) assert.ok(APPLE[style] >= APPLE[otherStyle], `${size} with ${style}, ${other} with ${otherStyle}`);
    }
  }
});

test('the colour roles of the contract keep their names (design/README.md)', async () => {
  const roles = 'bg card text text2 line accent onAccent pill onPill banner2 mapBase mapLo mapHi contour contourIdx label halo clabel lift poiBg poiFg runGreen runBlue runRed runBlack runFreeride runCasing runCasingBlack sosBg sosText bannerBg bannerText';
  const swift = BUILT.get('SchussTokens.swift');
  const fields = swift.slice(swift.indexOf('public struct SchussPalette'), swift.indexOf('public init(')).match(/public let \w+/g);
  assert.deepEqual(fields.map((field) => field.slice(11)), roles.split(' '));
});

test('a type role in another unit fails the build, named', async () => {
  const size = structuredClone(TOKENS);
  size.type.body.$value.fontSize.unit = 'rem';
  await assert.rejects(outputs(size), { message: 'typeBody: a size in rem, not px' });
  const tracking = structuredClone(TOKENS);
  tracking.type.title.$value.letterSpacing.unit = 'px';
  await assert.rejects(outputs(tracking), { message: 'typeTitle: a tracking in px, not em' });
  const numeric = structuredClone(TOKENS);
  numeric.type.figure.$value.fontVariantNumeric = 'slashed-zero';
  await assert.rejects(outputs(numeric), { message: 'typeFigure: font-variant-numeric slashed-zero, not normal or tabular-nums' });
});

test('a palette without a colour of the others fails the build, named', async () => {
  const tokens = structuredClone(TOKENS);
  delete tokens.color.poudreuse.dark.halo;
  await assert.rejects(outputs(tokens), {
    message: 'poudreuse dark: its colours are not those of givre light, in the same order',
  });
  const reordered = structuredClone(TOKENS);
  const { bg, ...rest } = reordered.color.givre.dark;
  reordered.color.givre.dark = { ...rest, bg };
  await assert.rejects(outputs(reordered), {
    message: 'givre dark: its colours are not those of givre light, in the same order',
  });
});

test('a colour outside the themes and the shared groups fails the build, named', async () => {
  // A palette is color.<theme>.<scheme>, with color.run.<scheme>, color.sos.<scheme> and
  // color.banner; any other colour would be written as an extra field of every palette, or of none.
  for (const path of [
    'color.heureRose.light.bg',
    'color.run.Dark.green',
    'color.givre.bg',
    'color.givre.light.map.base',
    'color.banner.light.text',
    'color.banner.night.deep.text',
    'glow.run.light.halo',
  ]) {
    const tokens = structuredClone(TOKENS);
    const keys = path.split('.');
    const name = keys.pop();
    const group = keys.reduce((parent, key) => (parent[key] ??= {}), tokens);
    group[name] = { $type: 'color', $value: '#FF0000' };
    await assert.rejects(outputs(tokens), { message: `${path}: a colour of no palette` }, path);
  }
});

test('a token the build cannot write fails the build, named', async () => {
  const rem = structuredClone(TOKENS);
  rem.touchTarget.$value.unit = 'rem';
  await assert.rejects(outputs(rem), { message: 'touchTarget: a dimension in rem, not px' });
  const number = structuredClone(TOKENS);
  number.opacity = { $type: 'number', $value: 0.5 };
  await assert.rejects(outputs(number), { message: 'opacity: no output for a token of type number' });
});

test('--check passes on a fresh build, and names each stale, missing and extra file', async () => {
  const dir = temporary();
  await run([dir]);
  assert.deepEqual(await run(['--check', dir]), { code: 0, out: [`${dir} is what the build writes`] });
  writeFileSync(join(dir, 'SchussTokens.kt'), `${readFileSync(join(dir, 'SchussTokens.kt'), 'utf8')}\n`);
  rmSync(join(dir, 'SchussTokens.swift'));
  // Unix lists a directory in the byte order of UTF-8, U+FFFD before U+1F600; the check sorts
  // the names as JavaScript does, U+1F600 first, so that its report is the same everywhere.
  writeFileSync(join(dir, '\uFFFD.css'), '');
  writeFileSync(join(dir, '\u{1F600}.css'), '');
  assert.deepEqual(await run(['--check', dir]), {
    code: 1,
    out: [
      `error: ${dir} is not what the build writes:\n` +
        'SchussTokens.swift: missing\n' +
        'SchussTokens.kt: not what the build writes\n' +
        '\u{1F600}.css: not written by the build\n' +
        '\uFFFD.css: not written by the build\n' +
        'Run `npm --prefix design run build`.',
    ],
  });
  // A dist/ that is missing: every file is, the themes then the marks.
  const none = join(dir, 'none');
  assert.deepEqual(await run(['--check', none]), {
    code: 1,
    out: [`error: ${none} is not what the build writes:\n${ALL.map((name) => `${name}: missing\n`).join('')}Run \`npm --prefix design run build\`.`],
  });
});

test('the build writes into design/dist/ by default, where the apps read it', () => {
  assert.equal(DIST, join(DESIGN, 'dist'));
});

test('--check reads the committed dist/ by default', async () => {
  const dist = join(DESIGN, 'dist');
  assert.deepEqual(await run(['--check']), { code: 0, out: [`${dist} is what the build writes`] });
});

test('the command line exits with the code of main, and refuses an argument it does not know', async () => {
  // One run of the command line, on its own arguments: a check of a missing directory exits with
  // 1, every file missing on stderr and nothing on stdout, not even from Style Dictionary. Then
  // main itself with each argument that it refuses: in a directory of its own, each writes nothing.
  const none = join(temporary(), 'none');
  const result = spawnSync(process.execPath, [BUILD, '--check', none], { encoding: 'utf8' });
  const missing = ALL.map((name) => `${name}: missing\n`).join('');
  assert.deepEqual([result.status, result.stdout, result.stderr], [1, '', `${none} is not what the build writes:\n${missing}Run \`npm --prefix design run build\`.\n`]);
  for (const [args, wrong] of [
    [['--chek'], '--chek'],
    [['-c'], '-c'],
    [['--check', '--x'], '--x'],
    [['a', 'b'], 'b'],
    [['--check', 'a', 'b'], 'b'],
    [['dir', '--check'], '--check'],
  ]) {
    const dir = temporary();
    const named = args.map((arg) => (arg.startsWith('-') ? arg : join(dir, arg)));
    const out = await run(named);
    assert.deepEqual([out.code, out.out.length, readdirSync(dir)], [64, 1, []], args.join(' '));
    assert.equal(out.out[0], `error: ${wrong.startsWith('-') ? wrong : join(dir, wrong)}: not an argument of the build\nusage: node build.mjs [--check] [dir]`, args.join(' '));
  }
});

