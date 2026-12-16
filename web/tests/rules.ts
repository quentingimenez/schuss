// The rules of the lane (web/CLAUDE.md) as functions of the code: tests/lane.test.ts applies them to
// src/, tests/build.test.ts to the built CSS, and tests/rules.test.ts shows that each one refuses
// what could get through it.
import { readFileSync } from 'node:fs';
import { relative, resolve } from 'node:path';
import ts from 'typescript';

export const WEB = resolve(import.meta.dirname, '..');
export const SRC = resolve(WEB, 'src');

// The variables that design/dist/schuss-theme.css defines.
export const THEME = readFileSync(resolve(WEB, '../design/dist/schuss-theme.css'), 'utf8');
export function themeVariables(css: string): Set<string> {
  return new Set([...css.matchAll(/(--schuss-[\w-]+)\s*:/g)].map(([, name]) => String(name)));
}

// The named colours of CSS, and its system colours, the deprecated ones included.
const NAMED = new Set(
  `aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond blue blueviolet
  brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk crimson cyan darkblue
  darkcyan darkgoldenrod darkgray darkgreen darkgrey darkkhaki darkmagenta darkolivegreen darkorange
  darkorchid darkred darksalmon darkseagreen darkslateblue darkslategray darkslategrey darkturquoise
  darkviolet deeppink deepskyblue dimgray dimgrey dodgerblue firebrick floralwhite forestgreen
  fuchsia gainsboro ghostwhite gold goldenrod gray green greenyellow grey honeydew hotpink indianred
  indigo ivory khaki lavender lavenderblush lawngreen lemonchiffon lightblue lightcoral lightcyan
  lightgoldenrodyellow lightgray lightgreen lightgrey lightpink lightsalmon lightseagreen
  lightskyblue lightslategray lightslategrey lightsteelblue lightyellow lime limegreen linen magenta
  maroon mediumaquamarine mediumblue mediumorchid mediumpurple mediumseagreen mediumslateblue
  mediumspringgreen mediumturquoise mediumvioletred midnightblue mintcream mistyrose moccasin
  navajowhite navy oldlace olive olivedrab orange orangered orchid palegoldenrod palegreen
  paleturquoise palevioletred papayawhip peachpuff peru pink plum powderblue purple rebeccapurple
  red rosybrown royalblue saddlebrown salmon sandybrown seagreen seashell sienna silver skyblue
  slateblue slategray slategrey snow springgreen steelblue tan teal thistle tomato turquoise violet
  wheat white whitesmoke yellow yellowgreen
  accentcolor accentcolortext activetext buttonborder buttonface buttontext canvas canvastext field
  fieldtext graytext highlight highlighttext linktext mark marktext selecteditem selecteditemtext
  visitedtext activeborder activecaption appworkspace background buttonhighlight buttonshadow
  captiontext inactiveborder inactivecaption inactivecaptiontext infobackground infotext menu
  menutext scrollbar threeddarkshadow threedface threedhighlight threedlightshadow threedshadow
  window windowframe windowtext`.split(/\s+/),
);

// Transparent black, as the minifier writes `transparent`.
const TRANSPARENT = new Set(['#0000', '#00000000']);

// The functions of CSS that make a colour from numbers. color-mix() mixes the colours it is given,
// which this check reads on their own.
const COLOUR_FUNCTION = /(?<![-\w])(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color|device-cmyk)\(/i;

// The declarations of `css` that write a colour from outside the theme: a hexadecimal colour (but
// transparent), a function that makes one, a named or system colour, or a variable of the theme that
// `defined` does not have. currentcolor, transparent and the keywords (inherit…) are not colours of
// their own. The declarations of the variables of the theme, from design/dist, are not checked.
export function foreignColours(css: string, defined: ReadonlySet<string>): string[] {
  const found: string[] = [];
  const declarations = css
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .matchAll(/([-\w]+)\s*:([^;{}]+)(?=[;}])/g);
  for (const [, property = '', value = ''] of declarations) {
    if (property.startsWith('--schuss-')) continue;
    const words = value.replace(/"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|url\([^)]*\)/g, '');
    const foreign =
      [...words.matchAll(/#[\da-f]+/gi)].some(([hex]) => !TRANSPARENT.has(hex.toLowerCase())) ||
      COLOUR_FUNCTION.test(words) ||
      [...words.matchAll(/(?<![-\w])[a-z]+(?![-\w(])/gi)].some(([word]) =>
        NAMED.has(word.toLowerCase()),
      ) ||
      [...words.matchAll(/var\(\s*(--schuss-[\w-]+)/g)].some(
        ([, name]) => !defined.has(String(name)),
      );
    if (foreign) found.push(`${property}:${value}`);
  }
  return found;
}

// The program of the app, from src/tsconfig.json, with the files of `extra` (path from src/ →
// text) added as if they were in src/.
export function program(extra: Record<string, string> = {}): ts.Program {
  const parsed = ts.getParsedCommandLineOfConfigFile(
    resolve(SRC, 'tsconfig.json'),
    {},
    {
      ...ts.sys,
      onUnRecoverableConfigFileDiagnostic: (diagnostic) => {
        throw new Error(ts.flattenDiagnosticMessageText(diagnostic.messageText, '\n'));
      },
    },
  );
  if (parsed === undefined) throw new Error('src/tsconfig.json cannot be read');
  const virtual = new Map(Object.entries(extra).map(([path, text]) => [resolve(SRC, path), text]));
  const host = ts.createCompilerHost(parsed.options);
  const real = {
    fileExists: host.fileExists.bind(host),
    readFile: host.readFile.bind(host),
    getSourceFile: host.getSourceFile.bind(host),
  };
  host.fileExists = (name) => virtual.has(resolve(name)) || real.fileExists(name);
  host.readFile = (name) => virtual.get(resolve(name)) ?? real.readFile(name);
  host.getSourceFile = (name, language, ...rest) => {
    const text = virtual.get(resolve(name));
    return text === undefined
      ? real.getSourceFile(name, language, ...rest)
      : ts.createSourceFile(name, text, language, true);
  };
  return ts.createProgram([...parsed.fileNames, ...virtual.keys()], parsed.options, host);
}

// The files of the app in `of`, by their path from src/.
export function appFiles(of: ts.Program): { path: string; file: ts.SourceFile }[] {
  return of
    .getSourceFiles()
    .map((file) => ({ path: relative(SRC, file.fileName).replaceAll('\\', '/'), file }))
    .filter(({ path }) => !path.startsWith('..') && !path.endsWith('.d.ts'));
}

// The attributes whose value no user reads: names, roles, identifiers, states.
export const TECHNICAL = new Set([
  'className',
  'role',
  'type',
  'key',
  'id',
  'htmlFor',
  'name',
  'lang',
  'dir',
  'href',
  'src',
  'rel',
  'target',
  'autoComplete',
  'inputMode',
  'aria-live',
  'aria-hidden',
  'aria-current',
  'aria-expanded',
  'aria-pressed',
  'aria-checked',
  'aria-selected',
  'aria-disabled',
  'aria-invalid',
  'aria-busy',
  'aria-atomic',
  'aria-modal',
  'aria-haspopup',
  'aria-controls',
  'aria-describedby',
  'aria-labelledby',
]);
const technical = (name: string) => TECHNICAL.has(name) || name.startsWith('data-');

// A token of a string that Tailwind reads as an arbitrary value or property, with or without a
// variant: `bg-[red]`, `border-(--schuss-nope)`, `hover:[color:red]`.
const ARBITRARY = /-[[(]|(?:^|:)!?\[[a-z-]+:/;

// The APIs that style an element outside the classes: `style`, and what writes a style sheet.
const STYLE_APIS = new Set(['style', 'cssText', 'setProperty', 'insertRule', 'adoptedStyleSheets']);

const line = (node: ts.Node) =>
  node.getSourceFile().getLineAndCharacterOfPosition(node.getStart()).line + 1;

// The texts of a string node: a literal, the parts of a template, or JSX text.
function texts(node: ts.Node): string[] {
  if (ts.isStringLiteralLike(node) || ts.isJsxText(node)) return [node.text];
  if (ts.isTemplateExpression(node)) {
    return [node.head.text, ...node.templateSpans.map((span) => span.literal.text)];
  }
  return [];
}

// Whether `type` is, or may be, a string that text() did not give: a literal, `string`, a template
// type, or `any`. A text of the contract carries the brand of strings.ts. A ReactNode that a view
// receives, such as its children, is checked where it is written: src/lib, which cannot import
// React, cannot make one.
function plainString(checker: ts.TypeChecker, type: ts.Type): boolean {
  if (type.aliasSymbol?.name === 'ReactNode') return false;
  if (type.isUnion()) return type.types.some((member) => plainString(checker, member));
  if (checker.getPropertyOfType(type, '__brand') !== undefined) return false;
  if (type.isIntersection()) return type.types.some((member) => plainString(checker, member));
  return (type.flags & (ts.TypeFlags.StringLike | ts.TypeFlags.Any)) !== 0;
}

// What `file` (at `path` from src/) does against the rules of the lane, as `path:line: what`:
// - in every file of src/, tests included: a class with an arbitrary value, which Tailwind would
//   read;
// - in the code of the app: a style outside the classes, a cast to a text of the contract outside
//   strings.ts, and in src/lib, React or JSX;
// - in a view (.tsx): a string that it writes itself, out of the argument of text() and the
//   value of a technical attribute; a value that it shows that is a string without text(); a
//   spread of attributes; a type assertion.
// `checker` is needed for the code of the app, not for its tests.
export function problems(path: string, file: ts.SourceFile, checker?: ts.TypeChecker): string[] {
  const found: string[] = [];
  const say = (node: ts.Node, what: string) => found.push(`${path}:${String(line(node))}: ${what}`);
  const test = /\.test\.tsx?$|^test\//.test(path);
  const view = !test && path.endsWith('.tsx');
  if (path.startsWith('lib/') && path.endsWith('.tsx')) say(file, 'JSX in src/lib');

  const visit = (node: ts.Node, free: boolean): void => {
    const parent = node.parent as ts.Node | undefined;
    const freeHere =
      free ||
      ts.isImportDeclaration(node) ||
      ts.isExportDeclaration(node) ||
      ts.isTypeNode(node) ||
      (ts.isJsxAttribute(node) && technical(node.name.getText())) ||
      (parent !== undefined &&
        ts.isCallExpression(parent) &&
        parent.arguments.some((argument) => argument === node) &&
        ts.isIdentifier(parent.expression) &&
        parent.expression.text === 'text');
    for (const text of texts(node)) {
      for (const token of text.split(/\s+/).filter((token) => ARBITRARY.test(token))) {
        say(node, `arbitrary class ${token}`);
      }
      if (view && !freeHere && text.trim() !== '')
        say(node, `writes ${JSON.stringify(text.trim())}`);
    }
    if (!test && checker !== undefined) {
      if (
        (ts.isPropertyAccessExpression(node) && STYLE_APIS.has(node.name.text)) ||
        (ts.isJsxAttribute(node) && node.name.getText() === 'style') ||
        (ts.isStringLiteralLike(node) && node.text === 'style')
      ) {
        say(node, 'style outside the classes');
      }
      if (ts.isAsExpression(node) || ts.isTypeAssertionExpression(node)) {
        if (view && node.type.getText() !== 'const') say(node, 'type assertion in a view');
        const target = checker.getTypeFromTypeNode(node.type);
        if (
          path !== 'lib/strings.ts' &&
          checker.getPropertyOfType(target, '__brand') !== undefined
        ) {
          say(node, 'cast to a text of the contract');
        }
      }
      if (
        path.startsWith('lib/') &&
        ts.isImportDeclaration(node) &&
        ts.isStringLiteral(node.moduleSpecifier) &&
        /^react(?:-dom)?(?:\/|$)/.test(node.moduleSpecifier.text)
      ) {
        say(node, `React in src/lib: ${node.moduleSpecifier.text}`);
      }
      if (view && ts.isJsxSpreadAttribute(node)) say(node, 'spread of attributes');
      if (
        view &&
        ts.isJsxExpression(node) &&
        node.expression !== undefined &&
        !(ts.isJsxAttribute(node.parent) && technical(node.parent.name.getText())) &&
        plainString(checker, checker.getTypeAtLocation(node.expression))
      ) {
        say(node, `shows a string without text(): ${node.expression.getText()}`);
      }
    }
    ts.forEachChild(node, (child) => {
      visit(child, freeHere);
    });
  };
  visit(file, false);
  return found;
}
