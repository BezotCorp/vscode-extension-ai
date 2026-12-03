import * as fs from 'node:fs/promises';
import * as path from 'node:path';

import type { RepositoryGuidanceCacheEntry } from './repository_guidance_cache_entry';

const CACHE_VERSION = 1;

type RepositoryGuidanceCacheFile = {
  version: typeof CACHE_VERSION;
  entries: Record<string, RepositoryGuidanceCacheEntry>;
};

export class RepositoryGuidanceCache {
  private saveQueue: Promise<void> = Promise.resolve();

  constructor(private readonly storagePath: string) {}

  async get(
    repositoryKey: string,
    sha: string,
    analyzerVersion: string,
    analyzerIdentity: string,
  ): Promise<RepositoryGuidanceCacheEntry | undefined> {
    const cache = await this.load();
    const entry = cache.entries[repositoryKey];

    if (
      !entry ||
      entry.sha !== sha ||
      entry.analyzerVersion !== analyzerVersion ||
      entry.analyzerIdentity !== analyzerIdentity
    ) {
      return undefined;
    }

    return entry;
  }

  async put(repositoryKey: string, entry: RepositoryGuidanceCacheEntry): Promise<void> {
    const operation = this.saveQueue.then(async () => {
      const cache = await this.load();

      cache.entries[repositoryKey] = entry;

      await this.write(cache);
    });

    this.saveQueue = operation.catch(() => undefined);

    await operation;
  }

  private async load(): Promise<RepositoryGuidanceCacheFile> {
    try {
      const content = await fs.readFile(this.filePath(), 'utf8');
      const parsed = JSON.parse(content) as unknown;

      if (!isCacheFile(parsed)) {
        return emptyCache();
      }

      return parsed;
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === 'ENOENT') {
        return emptyCache();
      }

      console.error(`BezotCorp AI: failed to load repository guidance cache: ${String(error)}`);

      return emptyCache();
    }
  }

  private async write(cache: RepositoryGuidanceCacheFile): Promise<void> {
    const directory = path.dirname(this.filePath());
    const temporary = `${this.filePath()}.tmp`;

    await fs.mkdir(directory, { recursive: true });

    try {
      await fs.writeFile(temporary, JSON.stringify(cache, null, 2), 'utf8');
      await fs.rename(temporary, this.filePath());
    } catch (error) {
      await fs.rm(temporary, { force: true }).catch(() => undefined);
      throw error;
    }
  }

  private filePath(): string {
    return path.join(this.storagePath, 'repository-guidance', 'cache.json');
  }
}

function emptyCache(): RepositoryGuidanceCacheFile {
  return {
    version: CACHE_VERSION,
    entries: {},
  };
}

function isCacheFile(value: unknown): value is RepositoryGuidanceCacheFile {
  if (!value || typeof value !== 'object') {
    return false;
  }

  const candidate = value as Partial<RepositoryGuidanceCacheFile>;

  return candidate.version === CACHE_VERSION && Boolean(candidate.entries) && typeof candidate.entries === 'object';
}
