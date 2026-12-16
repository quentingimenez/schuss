// JSON helpers of the contract tests: the reading of a JSON file as the contracts define it, and
// the JSON Patch operations (RFC 6902: add, remove, replace) that the case corpora use.

// The deepest nesting of arrays and objects a contract file may have.
export const MAX_DEPTH = 64;

const NUMBER = /-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?/y;

// Reads the bytes of a JSON file as contracts/README.md defines it: UTF-8 without a BOM, no key
// twice in an object, no lone surrogate in a string, every number finite as a double, at most
// MAX_DEPTH nested arrays and objects. Returns the value, and the text of each number by its
// JSON pointer, since JSON.parse reads `1.0` as the integer 1.
export function readContractJson(bytes) {
  const text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes);
  // JSON.parse refuses what is not JSON (a BOM included), with its own message.
  JSON.parse(text);
  const numbers = new Map();
  let at = 0;
  const skipSpace = () => {
    while (at < text.length && ' \t\n\r'.includes(text[at])) at += 1;
  };
  const string = () => {
    const start = at;
    at += 1;
    while (text[at] !== '"') at += text[at] === '\\' ? 2 : 1;
    at += 1;
    const value = JSON.parse(text.slice(start, at));
    if (!value.isWellFormed()) throw new SyntaxError(`a lone surrogate in ${text.slice(start, at)}`);
    return value;
  };
  const read = (pointer, depth) => {
    skipSpace();
    const char = text[at];
    if (char === '{' || char === '[') {
      if (depth === MAX_DEPTH) throw new SyntaxError(`more than ${MAX_DEPTH} nested arrays and objects`);
      at += 1;
      const object = char === '{';
      const value = object ? {} : [];
      skipSpace();
      while (text[at] !== (object ? '}' : ']')) {
        if (object) {
          skipSpace();
          const key = string();
          if (Object.hasOwn(value, key)) throw new SyntaxError(`duplicate key ${JSON.stringify(key)} in ${pointer || '/'}`);
          skipSpace();
          at += 1; // the colon
          // An own property, as JSON.parse makes: `value[key] =` would set the prototype for
          // a key named __proto__, and hide it from the schema and from the duplicate check.
          Object.defineProperty(value, key, {
            value: read(`${pointer}/${key.replaceAll('~', '~0').replaceAll('/', '~1')}`, depth + 1),
            enumerable: true,
            writable: true,
            configurable: true,
          });
        } else {
          value.push(read(`${pointer}/${value.length}`, depth + 1));
        }
        skipSpace();
        if (text[at] === ',') at += 1;
        skipSpace();
      }
      at += 1;
      return value;
    }
    if (char === '"') return string();
    NUMBER.lastIndex = at;
    const number = NUMBER.exec(text);
    if (number) {
      at = NUMBER.lastIndex;
      const value = Number(number[0]);
      if (!Number.isFinite(value)) throw new SyntaxError(`${number[0]} is beyond the doubles`);
      numbers.set(pointer, number[0]);
      return value;
    }
    const word = ['true', 'false', 'null'].find((literal) => text.startsWith(literal, at));
    at += word.length;
    return JSON.parse(word);
  };
  const value = read('', 0);
  return { value, numbers };
}

// The value of a JSON contract file, read as readContractJson does.
export function parseStrict(text) {
  return readContractJson(new TextEncoder().encode(text)).value;
}

function tokens(pointer) {
  if (pointer === '') return [];
  if (!pointer.startsWith('/')) throw new Error(`not a JSON pointer: ${pointer}`);
  return pointer
    .slice(1)
    .split('/')
    .map((token) => token.replaceAll('~1', '/').replaceAll('~0', '~'));
}

// An array index of RFC 6901: digits without a leading zero, within `limit`.
function index(token, limit, path) {
  const position = /^(0|[1-9]\d*)$/.test(token) ? Number(token) : Number.NaN;
  if (!(position <= limit)) throw new Error(`no ${path}`);
  return position;
}

// Applies the operations to a copy of the document. A path that does not exist is an error,
// so that a typo in a corpus fails instead of testing nothing.
export function applyPatch(document, operations) {
  let root = structuredClone(document);
  for (const { op, path, value } of operations) {
    const keys = tokens(path);
    if (keys.length === 0) {
      if (op !== 'replace') throw new Error(`${op} on the whole document`);
      root = structuredClone(value);
      continue;
    }
    const last = keys.pop();
    const parent = keys.reduce((node, key) => {
      if (node === null || typeof node !== 'object' || !Object.hasOwn(node, key)) throw new Error(`no ${path}`);
      return node[key];
    }, root);
    if (parent === null || typeof parent !== 'object') throw new Error(`no ${path}`);
    const isArray = Array.isArray(parent);
    if (op === 'add') {
      if (isArray) {
        const position = last === '-' ? parent.length : index(last, parent.length, path);
        parent.splice(position, 0, structuredClone(value));
      } else {
        parent[last] = structuredClone(value);
      }
      continue;
    }
    if (isArray) index(last, parent.length - 1, path);
    else if (!Object.hasOwn(parent, last)) throw new Error(`no ${path}`);
    if (op === 'replace') parent[last] = structuredClone(value);
    else if (op === 'remove' && isArray) parent.splice(Number(last), 1);
    else if (op === 'remove') delete parent[last];
    else throw new Error(`unknown operation ${op}`);
  }
  return root;
}
