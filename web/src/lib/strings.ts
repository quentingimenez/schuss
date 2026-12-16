// The texts of the app, from the contract strings/fr.json, which the build reads: every text that a
// view shows comes from here, by its key.
import fr from '../../../strings/fr.json';

export type TextKey = keyof typeof fr;

export function text(key: TextKey): string {
  return fr[key];
}
