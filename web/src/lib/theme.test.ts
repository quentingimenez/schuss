import fc from 'fast-check';
import { describe, expect, test } from 'vitest';

import {
  type Appearance,
  type Scheme,
  SCHEMES,
  STORAGE_KEY,
  THEMES,
  appearance,
  apply,
  follow,
} from './theme';

const givre = (scheme: Scheme): Appearance => ({ theme: 'givre', scheme });

// A stored format: under another key, the app would lose every preference stored before.
test('the preference stays under its key', () => {
  expect(STORAGE_KEY).toBe('schuss.appearance');
});

describe('appearance', () => {
  test('is Givre in the scheme of the device when nothing is stored', () => {
    expect(appearance(null, false)).toEqual(givre('light'));
    expect(appearance(null, true)).toEqual(givre('dark'));
  });

  test('takes the stored theme and scheme over those of the device', () => {
    expect(appearance('{"theme":"poudreuse","scheme":"light"}', true)).toEqual({
      theme: 'poudreuse',
      scheme: 'light',
    });
    expect(appearance('{"theme":"givre","scheme":"dark"}', false)).toEqual(givre('dark'));
  });

  test('keeps the scheme of the device when only a theme is stored', () => {
    expect(appearance('{"theme":"poudreuse"}', true)).toEqual({
      theme: 'poudreuse',
      scheme: 'dark',
    });
    expect(appearance('{"theme":"poudreuse"}', false)).toEqual({
      theme: 'poudreuse',
      scheme: 'light',
    });
  });

  // One stored value per way to misread a field: empty, in another case, the value of the other
  // field, not a string.
  test.each([
    '{"theme":"","scheme":""}',
    '{"theme":"Poudreuse","scheme":"Dark"}',
    '{"theme":"dark","scheme":"poudreuse"}',
    '{"theme":["poudreuse"],"scheme":["dark"]}',
    '{"theme":{"poudreuse":true},"scheme":1}',
  ])('ignores the fields it does not know in %s', (stored) => {
    expect(appearance(stored, true)).toEqual(givre('dark'));
    expect(appearance(stored, false)).toEqual(givre('light'));
  });

  test.each([
    '',
    'poudreuse',
    '{"theme":"poudreuse"',
    'null',
    '"poudreuse"',
    '["poudreuse","dark"]',
    '42',
    '{"__proto__":{"theme":"poudreuse","scheme":"dark"}}',
  ])('reads %j as nothing stored', (stored) => {
    expect(appearance(stored, true)).toEqual(givre('dark'));
    expect(appearance(stored, false)).toEqual(givre('light'));
  });

  // Whatever a version of the app, or the user, left in the storage.
  const storage = fc.oneof(
    fc.string(),
    fc.json(),
    fc
      .record({ theme: fc.jsonValue(), scheme: fc.jsonValue() })
      .map((value) => JSON.stringify(value)),
  );

  test('always gives one of the palettes of the theme', () => {
    fc.assert(
      fc.property(fc.option(storage), fc.boolean(), (stored, dark) => {
        const { theme, scheme } = appearance(stored, dark);
        expect(THEMES).toContain(theme);
        expect(SCHEMES).toContain(scheme);
      }),
    );
  });

  test('honours a stored theme and scheme, whatever else the storage holds', () => {
    fc.assert(
      fc.property(
        fc.dictionary(fc.string(), fc.jsonValue()),
        fc.constantFrom(...THEMES),
        fc.constantFrom(...SCHEMES),
        fc.boolean(),
        (rest, theme, scheme, dark) => {
          const stored = JSON.stringify({ ...rest, theme, scheme });
          expect(appearance(stored, dark)).toEqual({ theme, scheme });
        },
      ),
    );
  });

  test('follows the device unless a scheme of the palettes is stored', () => {
    const noScheme = fc
      .dictionary(fc.string(), fc.jsonValue())
      .filter((value) => !SCHEMES.some((scheme) => scheme === value.scheme));
    fc.assert(
      fc.property(noScheme, fc.boolean(), (value, dark) => {
        expect(appearance(JSON.stringify(value), dark).scheme).toBe(dark ? 'dark' : 'light');
      }),
    );
  });
});

const attributes = (root: HTMLElement) => [
  root.getAttribute('data-theme'),
  root.getAttribute('data-scheme'),
];

describe('apply', () => {
  test('sets the theme and the scheme on the root, where the theme of design/dist reads them', () => {
    const root = document.createElement('html');
    apply(root, { theme: 'poudreuse', scheme: 'dark' });
    expect(attributes(root)).toEqual(['poudreuse', 'dark']);
    apply(root, givre('light'));
    expect(attributes(root)).toEqual(['givre', 'light']);
  });
});

// A device whose scheme a test switches, as the query (prefers-color-scheme: dark) does.
class Device extends EventTarget {
  matches: boolean;

  constructor(dark: boolean) {
    super();
    this.matches = dark;
  }

  switchTo(dark: boolean) {
    this.matches = dark;
    this.dispatchEvent(new Event('change'));
  }
}

describe('follow', () => {
  test('applies the appearance at once, from the storage and the device', () => {
    const root = document.createElement('html');
    follow(root, () => '{"theme":"poudreuse"}', new Device(true));
    expect(attributes(root)).toEqual(['poudreuse', 'dark']);
  });

  test('follows the device when its scheme changes', () => {
    const root = document.createElement('html');
    const device = new Device(false);
    follow(root, () => null, device);
    device.switchTo(true);
    expect(attributes(root)).toEqual(['givre', 'dark']);
    device.switchTo(false);
    expect(attributes(root)).toEqual(['givre', 'light']);
  });

  test('keeps a stored scheme when the device changes', () => {
    const root = document.createElement('html');
    const device = new Device(false);
    follow(root, () => '{"scheme":"light"}', device);
    device.switchTo(true);
    expect(attributes(root)).toEqual(['givre', 'light']);
  });

  test('stops following the device once stopped', () => {
    const root = document.createElement('html');
    const device = new Device(false);
    const stop = follow(root, () => null, device);
    stop();
    device.switchTo(true);
    expect(attributes(root)).toEqual(['givre', 'light']);
  });

  test('reads a storage that the browser refuses as nothing stored', () => {
    const root = document.createElement('html');
    const refused = () => {
      throw new DOMException('The operation is insecure.', 'SecurityError');
    };
    follow(root, refused, new Device(true));
    expect(attributes(root)).toEqual(['givre', 'dark']);
  });
});
