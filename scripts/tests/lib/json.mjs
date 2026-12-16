// JSON helpers of the contract tests: a parser that refuses duplicate keys, and the JSON Patch
// operations (RFC 6902: add, remove, replace) that the case corpora use.

// JSON.parse, which also refuses an object that names a key twice: JSON.parse would keep the
// last value silently, where serde refuses the document.
export function parseStrict(text) {
  const value = JSON.parse(text);
  // One entry per open container: the keys seen for an object, null for an array.
  const open = [];
  for (let i = 0; i < text.length; i += 1) {
    const char = text[i];
    if (char === '"') {
      let end = i + 1;
      while (text[end] !== '"') end += text[end] === '\\' ? 2 : 1;
      let next = end + 1;
      while (/\s/.test(text[next])) next += 1;
      const keys = open.at(-1);
      if (text[next] === ':' && keys) {
        const key = JSON.parse(text.slice(i, end + 1));
        if (keys.has(key)) throw new SyntaxError(`duplicate key ${JSON.stringify(key)}`);
        keys.add(key);
      }
      i = end;
    } else if (char === '{') {
      open.push(new Set());
    } else if (char === '[') {
      open.push(null);
    } else if (char === '}' || char === ']') {
      open.pop();
    }
  }
  return value;
}

function tokens(pointer) {
  if (pointer === '') return [];
  if (!pointer.startsWith('/')) throw new Error(`not a JSON pointer: ${pointer}`);
  return pointer
    .slice(1)
    .split('/')
    .map((token) => token.replaceAll('~1', '/').replaceAll('~0', '~'));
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
      if (node === null || typeof node !== 'object' || !(key in node)) throw new Error(`no ${path}`);
      return node[key];
    }, root);
    const isArray = Array.isArray(parent);
    if (op === 'add') {
      if (isArray) parent.splice(last === '-' ? parent.length : Number(last), 0, structuredClone(value));
      else parent[last] = structuredClone(value);
      continue;
    }
    if (!(last in parent)) throw new Error(`no ${path}`);
    if (op === 'replace') parent[last] = structuredClone(value);
    else if (op === 'remove' && isArray) parent.splice(Number(last), 1);
    else if (op === 'remove') delete parent[last];
    else throw new Error(`unknown operation ${op}`);
  }
  return root;
}
