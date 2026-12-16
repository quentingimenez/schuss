// Writes fixtures/minimal/corpus.jsonl, the expanded case corpus that the core reads, from
// fixtures/minimal/cases.json: `npm run fixtures`. A test fails while it is not up to date.
import { writeFileSync } from 'node:fs';

import { BASE, BASE_TEXT, CORPUS, EXPANDED_PATH, cases, render } from './lib/bundle.mjs';

writeFileSync(new URL(`../../${EXPANDED_PATH}`, import.meta.url), render(cases(BASE, BASE_TEXT, CORPUS)));
