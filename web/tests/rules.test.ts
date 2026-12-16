// The rules of tests/rules.ts refuse what the review of the lane found could get through them, and
// let through what the app does.
import ts from 'typescript';
import { describe, expect, test } from 'vitest';

import { appFiles, foreignColours, problems, program } from './rules';

describe('foreignColours', () => {
  const defined = new Set(['--schuss-bg', '--schuss-accent']);

  test.each([
    ['.a{background-color:red}', 'background-color:red'],
    ['.a{color:tomato;}', 'color:tomato'],
    ['.a{border-color:var(--schuss-nope)}', 'border-color:var(--schuss-nope)'],
    ['.a{color:#fff}', 'color:#fff'],
    ['.a{color:#FFFFFF80}', 'color:#FFFFFF80'],
    ['.a{box-shadow:0 1px 2px rgb(0 0 0 / .1)}', 'box-shadow:0 1px 2px rgb(0 0 0 / .1)'],
    ['.a{color:oklch(62% .2 30)}', 'color:oklch(62% .2 30)'],
    ['.a{color:color(srgb 1 0 0)}', 'color:color(srgb 1 0 0)'],
    ['.a{fill:Canvas}', 'fill:Canvas'],
    ['.a{color:var(--x, crimson)}', 'color:var(--x, crimson)'],
    [
      '.a{color:color-mix(in oklab, var(--schuss-bg) 50%, red)}',
      'color:color-mix(in oklab, var(--schuss-bg) 50%, red)',
    ],
    ['*{--tw-ring-offset-color:#fff}', '--tw-ring-offset-color:#fff'],
    ['@property --tw-shadow-color{syntax:"*";initial-value:#0000001a}', 'initial-value:#0000001a'],
    ['@media (prefers-color-scheme:dark){.a{color:red}}', 'color:red'],
  ])('refuses %s', (css, declaration) => {
    expect(foreignColours(css, defined)).toEqual([declaration]);
  });

  test.each([
    '.a{color:var(--schuss-bg)}',
    '.a{background-color:var( --schuss-accent )}',
    '.a{color:currentColor;border-color:currentcolor}',
    '.a{color:inherit;background-color:transparent}',
    '.a{background-color:#0000;outline-color:#00000000}',
    '.a{color:color-mix(in oklab, currentcolor 50%, transparent)}',
    ':root{--schuss-bg:#edf1f4;--schuss-pill:#000}',
    '@media (prefers-color-scheme:dark){:root{color-scheme:dark}}',
    '@supports (color:rgb(from red r g b)){.a{color:var(--schuss-bg)}}',
    '.a{font-family:"Apple Color Emoji", "Red Hat", sans-serif}',
    '.a{background:url(#abc) no-repeat}',
    '/* color: red; */ .a{color:var(--schuss-bg)}',
    '.hover\\:bg-accent:hover{background-color:var(--schuss-accent)}',
  ])('accepts %s', (css) => {
    expect(foreignColours(css, defined)).toEqual([]);
  });
});

// Views that try to get a text, a colour or a style past the rules, and one that keeps them.
const FILES = {
  '__rules__/greeting.tsx': `const greeting = 'Bonjour';
export const A = () => <p>{greeting}</p>;`,
  '__rules__/ternary.tsx': `export const B = ({ x }: { x: boolean }) => <p>{x ? 'Oui' : 'Non'}</p>;`,
  '__rules__/prop.tsx': `const Pill = ({ label }: { label: string }) => <span>{label}</span>;
export const C = () => <Pill label="Ouvert" />;`,
  '__rules__/jsx-text.tsx': `export const D = () => <p>Bonjour</p>;`,
  '__rules__/lib-text.ts': `export const GREETING: string = 'Bonjour';`,
  '__rules__/lib-constant.tsx': `import { GREETING } from './lib-text';
export const E = () => <p title={GREETING}>{GREETING}</p>;`,
  '__rules__/cast.tsx': `import { GREETING } from './lib-text';
import type { Text } from '../lib/strings';
export const F = () => <p>{GREETING as Text}</p>;`,
  '__rules__/forge.ts': `import type { Text } from '../lib/strings';
export const FORGED = 'Bonjour' as Text;`,
  '__rules__/spread.tsx': `export const G = (props: { title: string }) => <p {...props} />;`,
  '__rules__/style.tsx': `export const H = () => <p style={{ color: 'crimson' }} />;`,
  '__rules__/style-api.ts': `export const paint = (root: HTMLElement) => root.style.setProperty('color', 'red');`,
  '__rules__/arbitrary.tsx': `export const I = () => <p className="bg-[red] text-[tomato] border-(--schuss-nope)" />;`,
  '__rules__/arbitrary.ts': `export const CLASSES = \`hover:[color:red] w-[37px]\`;`,
  'lib/__rules__.ts': `import { useState } from 'react';
export const useOpen = () => useState(false);`,
  'lib/__rules__.tsx': `export const J = () => null;`,
  '__rules__/kept.tsx': `import type { ReactNode } from 'react';
import { text } from '../lib/strings';
type Tone = 'quiet' | 'loud';
export const K = ({ open, tone, count, children }: { open: boolean; tone: Tone; count: number; children: ReactNode }) => (
  <p role="status" className={open ? 'bg-accent text-on-accent' : 'bg-card'} data-tone={tone} aria-live="polite" aria-label={text('app.name')}>
    {open && text('map.loading')}
    {count}
    {children}
  </p>
);`,
  'lib/__kept__.ts': `export const DEVICE = '(prefers-color-scheme: dark)';
export const KEY = 'schuss.appearance';`,
};

describe('problems', () => {
  const checked = program(FILES);
  const checker = checked.getTypeChecker();
  const found = new Map(
    appFiles(checked).map(({ path, file }) => [path, problems(path, file, checker)]),
  );

  test.each([
    [
      '__rules__/greeting.tsx',
      ['1: writes "Bonjour"', '2: shows a string without text(): greeting'],
    ],
    [
      '__rules__/ternary.tsx',
      ["1: shows a string without text(): x ? 'Oui' : 'Non'", '1: writes "Oui"', '1: writes "Non"'],
    ],
    ['__rules__/prop.tsx', ['1: shows a string without text(): label', '2: writes "Ouvert"']],
    ['__rules__/jsx-text.tsx', ['1: writes "Bonjour"']],
    [
      '__rules__/lib-constant.tsx',
      ['2: shows a string without text(): GREETING', '2: shows a string without text(): GREETING'],
    ],
    ['__rules__/cast.tsx', ['3: type assertion in a view', '3: cast to a text of the contract']],
    ['__rules__/forge.ts', ['2: cast to a text of the contract']],
    ['__rules__/spread.tsx', ['1: spread of attributes']],
    ['__rules__/style.tsx', ['1: style outside the classes', '1: writes "crimson"']],
    ['__rules__/style-api.ts', ['1: style outside the classes', '1: style outside the classes']],
    [
      '__rules__/arbitrary.tsx',
      [
        '1: arbitrary class bg-[red]',
        '1: arbitrary class text-[tomato]',
        '1: arbitrary class border-(--schuss-nope)',
      ],
    ],
    [
      '__rules__/arbitrary.ts',
      ['1: arbitrary class hover:[color:red]', '1: arbitrary class w-[37px]'],
    ],
    ['lib/__rules__.ts', ['1: React in src/lib: react']],
    ['lib/__rules__.tsx', ['1: JSX in src/lib']],
    ['__rules__/kept.tsx', []],
    ['lib/__kept__.ts', []],
  ])('%s', (path, expected) => {
    expect(found.get(path)).toEqual(expected.map((what) => `${path}:${what}`));
  });

  test('a test of the app may write texts, but no arbitrary class', () => {
    const path = 'lib/x.test.ts';
    const file = ts.createSourceFile(
      path,
      `expect('Bonjour').toBe('bg-[red]');`,
      ts.ScriptTarget.Latest,
      true,
    );
    expect(problems(path, file)).toEqual([`${path}:1: arbitrary class bg-[red]`]);
  });
});
