// @vitest-environment node
// The CSS that the build ships holds no colour from outside the theme of design/dist: Tailwind has
// no palette and no shadow of its own, and reads its classes in src/ only, never in the strings of
// tests/.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { build, type Plugin } from 'vite';
import { describe, expect, test } from 'vitest';

import { THEME, WEB, foreignColours, themeVariables } from './rules';

const DEFINED = themeVariables(THEME);

// The CSS of the build of the app, with `classes` added to the classes that Tailwind finds.
async function shipped(classes: string): Promise<string> {
  const probe: Plugin = {
    name: 'probe',
    enforce: 'pre',
    load(id) {
      if (!id.endsWith('/src/index.css')) return null;
      return `${readFileSync(id, 'utf8')}\n@source inline(${JSON.stringify(classes)});\n`;
    },
  };
  const built = await build({
    root: WEB,
    configFile: resolve(WEB, 'vite.config.ts'),
    logLevel: 'silent',
    build: { write: false },
    plugins: [probe],
  });
  const outputs = [built].flat() as { output: { fileName: string; source?: unknown }[] }[];
  return outputs
    .flatMap(({ output }) => output)
    .filter(({ fileName }) => fileName.endsWith('.css'))
    .map(({ source }) => String(source))
    .join('\n');
}

// Classes of the palette and of the shadows of Tailwind, which the app does not have.
const TAILWIND = `bg-red-500 text-white bg-black text-gray-950 border-gray-200 divide-gray-200
  outline-blue-500 ring-red-500 ring-offset-white fill-green-700 stroke-sky-500 accent-pink-500
  caret-black decoration-amber-400 placeholder-gray-400 from-indigo-500 via-purple-500 to-pink-500
  shadow-sm shadow-md shadow-red-500 inset-shadow-sm drop-shadow-md text-shadow-md`;

describe('the CSS of the build', { timeout: 60_000 }, () => {
  test('styles the app with the colours of the theme, and with nothing of Tailwind', async () => {
    const css = await shipped(TAILWIND);
    expect(css).toContain('.bg-bg{background-color:var(--schuss-bg)}');
    expect(css).toContain('.text-text{color:var(--schuss-text)}');
    expect(foreignColours(css, DEFINED)).toEqual([]);
    const made = TAILWIND.split(/\s+/).filter((name) => css.includes(`.${name}{`));
    expect(made).toEqual([]);
  });

  test('would show the white of the rings of Tailwind', async () => {
    expect(foreignColours(await shipped('ring-2'), DEFINED)).toContain('initial-value:#fff');
  });

  test('would show a colour that a class writes itself', async () => {
    const css = await shipped('bg-[red] text-[tomato] border-(--schuss-nope)');
    expect(foreignColours(css, DEFINED).sort()).toEqual(
      ['background-color:red', 'border-color:var(--schuss-nope)', 'color:tomato'].sort(),
    );
  });
});
