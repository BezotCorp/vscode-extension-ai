import * as dns from 'node:dns/promises';
import { BlockList, isIP } from 'node:net';

const LOCAL_IPV4: ReadonlyArray<readonly [string, number]> = [
  ['0.0.0.0', 8],
  ['10.0.0.0', 8],
  ['100.64.0.0', 10],
  ['127.0.0.0', 8],
  ['169.254.0.0', 16],
  ['172.16.0.0', 12],
  ['192.0.0.0', 24],
  ['192.168.0.0', 16],
  ['198.18.0.0', 15],
  ['224.0.0.0', 4],
  ['240.0.0.0', 4],
];

const local = new BlockList();

for (const [network, prefix] of LOCAL_IPV4) {
  const [a, b, c, d] = network.split('.').map(Number);
  const high = ((a << 8) | b).toString(16);
  const low = ((c << 8) | d).toString(16);

  // IPv4-mapped IPv6 addresses are matched by the IPv4 rule itself; the other embeddings need their own.
  local.addSubnet(network, prefix, 'ipv4');
  local.addSubnet(`64:ff9b::${network}`, 96 + prefix, 'ipv6');
  local.addSubnet(`2002:${high}:${low}::`, 16 + prefix, 'ipv6');
  local.addSubnet(`::${network}`, 96 + prefix, 'ipv6');
}

local.addAddress('::', 'ipv6');
local.addAddress('::1', 'ipv6');
local.addSubnet('64:ff9b:1::', 48, 'ipv6');
local.addSubnet('fc00::', 7, 'ipv6');
local.addSubnet('fe80::', 10, 'ipv6');
local.addSubnet('fec0::', 10, 'ipv6');
local.addSubnet('ff00::', 8, 'ipv6');

export type NetworkAddress = { address: string; family: number };

export function isLocalAddress(address: string): boolean {
  const family = isIP(address);

  return family !== 0 && local.check(address, family === 4 ? 'ipv4' : 'ipv6');
}

// Loopback, link-local (cloud metadata), private ranges and local names, as the URL itself shows them.
export function isLocalOrPrivateHost(hostname: string): boolean {
  const host = bareHost(hostname);

  return (
    host === 'localhost' ||
    host.endsWith('.localhost') ||
    host.endsWith('.local') ||
    host.endsWith('.internal') ||
    isLocalAddress(host)
  );
}

// Every address the request could be sent to. The connection must use these and resolve nothing again.
export async function resolveDestination(hostname: string, signal?: AbortSignal): Promise<NetworkAddress[]> {
  signal?.throwIfAborted();

  const host = bareHost(hostname);
  const family = isIP(host);

  if (family !== 0) {
    return [{ address: host, family }];
  }

  if (!signal) {
    return dns.lookup(host, { all: true });
  }

  return new Promise((resolve, reject) => {
    const abort = () => reject(signal.reason);
    signal.addEventListener('abort', abort, { once: true });

    void dns
      .lookup(host, { all: true })
      .then(resolve, reject)
      .finally(() => {
        signal.removeEventListener('abort', abort);
      });
  });
}

function bareHost(hostname: string): string {
  return hostname
    .toLowerCase()
    .replace(/^\[|\]$/g, '')
    .replace(/\.$/, '');
}
