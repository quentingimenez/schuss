// Whether `url` is on the origin of the preview, `baseURL`: the same scheme, host and port. A prefix
// of the text is not enough: http://127.0.0.1:41800/ and http://127.0.0.1:4180@other.host/ start
// like http://127.0.0.1:4180.
export function inPreview(url: string, baseURL: string): boolean {
  return new URL(url).origin === new URL(baseURL).origin;
}
