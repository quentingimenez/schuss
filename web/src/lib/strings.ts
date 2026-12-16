// The texts of the app, from the contract strings/fr.json, which the build reads: every text that a
// view shows comes from here, by its key.
import fr from '../../../strings/fr.json' with { type: 'json' };

export type TextKey = keyof typeof fr;

// A text of the contract. Only text() makes one, and a view shows no other string
// (tests/rules.ts).
export type Text = string & { readonly __brand: 'Text' };

export function text(key: TextKey): Text {
  return fr[key] as Text;
}
