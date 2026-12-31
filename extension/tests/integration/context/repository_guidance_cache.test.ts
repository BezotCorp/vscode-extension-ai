import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { RepositoryGuidanceCache } from '../../../src/context/repository_guidance_cache';
import type { RepositoryGuidanceCacheEntry } from '../../../src/context/repository_guidance_cache_entry';

let storage: string;

describe('RepositoryGuidanceCache', () => {
  beforeEach(async () => {
    storage = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'bezotcorp-guidance-cache-')));
  });

  afterEach(async () => {
    await fs.rm(storage, { recursive: true, force: true });
  });

  it('stores and retrieves an entry only for the same analysis contract', async () => {
    const cache = new RepositoryGuidanceCache(storage);
    const entry = makeEntry();

    await cache.put('repository', entry);

    await expect(cache.get('repository', entry.sha, entry.analyzerVersion, entry.analyzerIdentity)).resolves.toEqual(
      entry,
    );

    await expect(
      cache.get('repository', 'b'.repeat(64), entry.analyzerVersion, entry.analyzerIdentity),
    ).resolves.toBeUndefined();

    await expect(
      cache.get('repository', entry.sha, 'different-version', entry.analyzerIdentity),
    ).resolves.toBeUndefined();

    await expect(cache.get('repository', entry.sha, entry.analyzerVersion, 'different-model')).resolves.toBeUndefined();
  });

  it('preserves concurrent writes made through the same long-lived cache', async () => {
    const cache = new RepositoryGuidanceCache(storage);

    await Promise.all([
      cache.put('one', makeEntry({ sha: '1'.repeat(64) })),
      cache.put('two', makeEntry({ sha: '2'.repeat(64) })),
      cache.put('three', makeEntry({ sha: '3'.repeat(64) })),
    ]);

    await expect(cache.get('one', '1'.repeat(64), '1', 'test:model')).resolves.toBeDefined();
    await expect(cache.get('two', '2'.repeat(64), '1', 'test:model')).resolves.toBeDefined();
    await expect(cache.get('three', '3'.repeat(64), '1', 'test:model')).resolves.toBeDefined();
  });

  it('ignores an obsolete cache schema', async () => {
    const directory = path.join(storage, 'repository-guidance');

    await fs.mkdir(directory, { recursive: true });
    await fs.writeFile(
      path.join(directory, 'cache.json'),
      JSON.stringify({
        version: 1,
        entries: {
          repository: makeEntry(),
        },
      }),
      'utf8',
    );

    const cache = new RepositoryGuidanceCache(storage);

    await expect(cache.get('repository', 'a'.repeat(64), '1', 'test:model')).resolves.toBeUndefined();
  });

  it('ignores malformed persisted entries instead of trusting them', async () => {
    const directory = path.join(storage, 'repository-guidance');

    await fs.mkdir(directory, { recursive: true });
    await fs.writeFile(
      path.join(directory, 'cache.json'),
      JSON.stringify({
        version: 2,
        entries: {
          repository: {
            source: 'AGENTS.md',
            sha: 'not-a-sha',
            analyzerVersion: '1',
            analyzerIdentity: 'test:model',
            analyzedAt: new Date().toISOString(),
            instructions: [],
          },
        },
      }),
      'utf8',
    );

    const cache = new RepositoryGuidanceCache(storage);

    await expect(cache.get('repository', 'a'.repeat(64), '1', 'test:model')).resolves.toBeUndefined();
  });

  it('accepts an empty cached instruction set', async () => {
    const cache = new RepositoryGuidanceCache(storage);
    const entry = makeEntry({ instructions: [] });

    await cache.put('repository', entry);

    await expect(cache.get('repository', entry.sha, entry.analyzerVersion, entry.analyzerIdentity)).resolves.toEqual(
      entry,
    );
  });
});

function makeEntry(overrides: Partial<RepositoryGuidanceCacheEntry> = {}): RepositoryGuidanceCacheEntry {
  return {
    source: 'AGENTS.md',
    sha: 'a'.repeat(64),
    analyzerVersion: '1',
    analyzerIdentity: 'test:model',
    analyzedAt: '2026-12-03T00:00:00.000Z',
    instructions: [
      {
        source: 'AGENTS.md',
        instruction: 'Use repository conventions.',
      },
    ],
    ...overrides,
  };
}
