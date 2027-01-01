import * as http from 'node:http';
import type { AddressInfo } from 'node:net';
import * as zlib from 'node:zlib';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';

import { sendRequest } from '../send_request';

const loopback = [{ address: '127.0.0.1', family: 4 }];
const signal = () => new AbortController().signal;

let server: http.Server;
let port: number;

describe('sendRequest', () => {
  beforeAll(async () => {
    server = http.createServer((request, response) => {
      if (request.url === '/compressed') {
        response.writeHead(200, { 'content-encoding': 'gzip' });
        response.end(zlib.gzipSync('unpacked'));
        return;
      }

      if (request.url === '/redirect') {
        response.writeHead(302, { location: 'http://127.0.0.1/elsewhere' });
        response.end();
        return;
      }

      response.end(request.headers.host);
    });

    await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
    port = (server.address() as AddressInfo).port;
  });

  afterAll(() => {
    server.close();
  });

  const get = (url: string) => sendRequest(new URL(url), { method: 'GET', signal: signal(), addresses: loopback });

  it('connects to the given address without resolving the name again, keeping the name for the server', async () => {
    const response = await get(`http://never-resolvable.invalid:${port}/`);

    expect(await response.text()).toBe(`never-resolvable.invalid:${port}`);
  });

  it('decodes a compressed body', async () => {
    expect(await (await get(`http://name.invalid:${port}/compressed`)).text()).toBe('unpacked');
  });

  it('returns a redirect without following it', async () => {
    const response = await get(`http://name.invalid:${port}/redirect`);

    expect(response.status).toBe(302);
    expect(response.headers.get('location')).toBe('http://127.0.0.1/elsewhere');
  });

  it('refuses credentials in the URL and ports browsers block', async () => {
    await expect(get(`http://user:secret@name.invalid:${port}/`)).rejects.toThrow('fetch failed');
    await expect(get('http://name.invalid:25/')).rejects.toThrow('fetch failed');
  });
});
