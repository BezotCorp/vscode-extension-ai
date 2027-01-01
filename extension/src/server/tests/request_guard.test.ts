import type * as http from 'node:http';
import { describe, expect, it } from 'vitest';
import { isLocalProgramRequest } from '../request_guard';

describe('isLocalProgramRequest', () => {
  const ask = (headers: http.IncomingHttpHeaders) => isLocalProgramRequest({ headers } as http.IncomingMessage);

  it('accepts a request to a loopback address, with or without a port', () => {
    expect(ask({ host: '127.0.0.1:4190' })).toBe(true);
    expect(ask({ host: 'localhost' })).toBe(true);
    expect(ask({ host: 'LOCALHOST:80' })).toBe(true);
    expect(ask({ host: '[::1]:4190' })).toBe(true);
  });

  it('refuses a request a browser made on behalf of a web page', () => {
    expect(ask({ host: '127.0.0.1:4190', origin: 'https://evil.example' })).toBe(false);
    expect(ask({ host: '127.0.0.1:4190', origin: '' })).toBe(false);
  });

  it('refuses a Host that is not the loopback address, as in DNS rebinding', () => {
    expect(ask({ host: 'evil.example:4190' })).toBe(false);
    expect(ask({ host: '127.0.0.1.evil.example' })).toBe(false);
    expect(ask({ host: 'localhost.evil.example' })).toBe(false);
    expect(ask({ host: '127.0.0.1:abc' })).toBe(false);
    expect(ask({})).toBe(false);
  });
});
