import type * as http from 'node:http';

// The bridge is meant for programs on this machine, not for web pages. A browser does not always send Origin: a
// plain GET from a page (image, script, navigation) has none, but it carries Sec-Fetch-Site. A page using DNS
// rebinding sends a Host that is not the loopback address.
export function isLocalProgramRequest(req: http.IncomingMessage): boolean {
  if (req.headers.origin !== undefined) {
    return false;
  }

  // "none" is an address typed by the user, not a page's request.
  const site = req.headers['sec-fetch-site'];

  if (site !== undefined && site !== 'none') {
    return false;
  }

  const host = (req.headers.host ?? '').toLowerCase();

  return /^(127\.0\.0\.1|localhost|\[::1\])(:\d+)?$/.test(host);
}
