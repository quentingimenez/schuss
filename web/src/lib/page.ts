// What the app needs of its page, index.html: the element that React renders into.
export function rootOf(page: Document): HTMLElement {
  const root = page.getElementById('root');
  if (root === null) throw new Error('index.html has no #root');
  return root;
}
