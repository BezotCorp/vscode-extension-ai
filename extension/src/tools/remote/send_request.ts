import * as http from 'node:http';
import * as https from 'node:https';
import type { LookupFunction } from 'node:net';
import { pipeline, Readable } from 'node:stream';
import * as zlib from 'node:zlib';

import { BLOCKED_PORTS } from './blocked_ports';
import type { NetworkAddress } from './network_destination';

export type OutgoingRequest = {
  method: string;
  body?: string;
  signal: AbortSignal;
  // Where the name was found to point: the only places this request may connect to.
  addresses: NetworkAddress[];
};

// What fetch would do, without redirects, except that the name is never resolved a second time. Failures have the
// shape of fetch failures.
export function sendRequest(url: URL, request: OutgoingRequest): Promise<Response> {
  return new Promise((resolve, reject) => {
    const fail = (cause: unknown) => reject(Object.assign(new TypeError('fetch failed'), { cause }));

    if (url.username || url.password) {
      fail(new Error('a URL with credentials cannot be requested'));
      return;
    }

    if (url.port && BLOCKED_PORTS.has(Number(url.port))) {
      fail(new Error('bad port'));
      return;
    }

    const body = request.body === undefined ? undefined : Buffer.from(request.body, 'utf8');
    const lookup: LookupFunction = (_hostname, options, callback) => {
      if (options.all) {
        callback(null, request.addresses);
      } else {
        callback(null, request.addresses[0].address, request.addresses[0].family);
      }
    };
    const outgoing = (url.protocol === 'https:' ? https : http).request(
      url,
      {
        method: request.method,
        signal: request.signal,
        lookup,
        // A pooled connection would have been opened for another resolution.
        agent: false,
        headers: {
          accept: '*/*',
          'accept-encoding': 'gzip, deflate, br',
          'user-agent': 'node',
          ...(body && { 'content-type': 'text/plain;charset=UTF-8' }),
          ...((body || request.method === 'POST' || request.method === 'PUT') && {
            'content-length': String(body?.length ?? 0),
          }),
        },
      },
      (incoming) => {
        try {
          resolve(toResponse(request.method, incoming));
        } catch (error) {
          incoming.destroy();
          fail(error);
        }
      },
    );

    outgoing.on('error', (error) => (request.signal.aborted ? reject(error) : fail(error)));
    outgoing.end(body);
  });
}

function toResponse(method: string, incoming: http.IncomingMessage): Response {
  const status = incoming.statusCode ?? 0;
  const headers = new Headers();

  for (let index = 0; index < incoming.rawHeaders.length; index += 2) {
    headers.append(incoming.rawHeaders[index], incoming.rawHeaders[index + 1]);
  }

  const init = { status, statusText: incoming.statusMessage, headers };

  if (method === 'HEAD' || status === 204 || status === 205 || status === 304) {
    incoming.resume();
    return new Response(null, init);
  }

  const encoding = headers.get('content-encoding')?.trim().toLowerCase();
  const decoder =
    encoding === 'gzip' || encoding === 'x-gzip'
      ? zlib.createGunzip()
      : encoding === 'deflate'
        ? zlib.createInflate()
        : encoding === 'br'
          ? zlib.createBrotliDecompress()
          : undefined;
  // Errors reach the reader through the last stream.
  const stream: Readable = decoder ? pipeline(incoming, decoder, () => undefined) : incoming;

  return new Response(Readable.toWeb(stream) as ReadableStream<Uint8Array>, init);
}
