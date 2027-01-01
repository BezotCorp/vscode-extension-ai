import { describe, expect, it } from 'vitest';

import { isLocalAddress, isLocalOrPrivateHost, resolveDestination } from '../network_destination';

describe('isLocalAddress', () => {
  it.each([
    '127.0.0.1',
    '10.1.2.3',
    '100.64.0.1',
    '169.254.169.254',
    '172.31.255.255',
    '192.168.1.1',
    '224.0.0.1',
    '::',
    '::1',
    'fe80::1',
    'fd00::1',
    '::ffff:127.0.0.1',
    '::ffff:a9fe:a9fe',
    '64:ff9b::7f00:1',
    '2002:c0a8:0101::1',
    '::10.0.0.1',
  ])('counts %s as local', (address) => {
    expect(isLocalAddress(address)).toBe(true);
  });

  it.each(['93.184.216.34', '172.32.0.1', '2606:4700::1111', '::ffff:8.8.8.8', '64:ff9b::808:808', 'example.com'])(
    'does not count %s as local',
    (address) => {
      expect(isLocalAddress(address)).toBe(false);
    },
  );
});

describe('isLocalOrPrivateHost', () => {
  it('recognizes local names and bracketed addresses', () => {
    for (const host of ['localhost', 'LOCALHOST.', 'a.localhost', 'printer.local', 'svc.internal', '[::1]']) {
      expect(isLocalOrPrivateHost(host), host).toBe(true);
    }

    expect(isLocalOrPrivateHost('localhost.example.com')).toBe(false);
  });
});

describe('resolveDestination', () => {
  it('takes an address written in the URL as it is', async () => {
    expect(await resolveDestination('[::1]')).toEqual([{ address: '::1', family: 6 }]);
    expect(await resolveDestination('192.0.2.1')).toEqual([{ address: '192.0.2.1', family: 4 }]);
  });
});
