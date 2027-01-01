import { randomUUID } from 'node:crypto';
import * as fs from 'node:fs/promises';
import * as path from 'node:path';

import type { RepositoryGuidanceCacheEntry } from './repository_guidance_cache_entry';
import { AGENTS_FILE_NAME, createRepositoryInstruction, type RepositoryInstruction } from './repository_instruction';

const CACHE_VERSION = 2;

// The persisted form repeats the file name on the entry and on each instruction. It exists only here.
type PersistedEntry = Omit<RepositoryGuidanceCacheEntry, 'instructions'> & {
  source: typeof AGENTS_FILE_NAME;
  instructions: (RepositoryInstruction & { source: typeof AGENTS_FILE_NAME })[];
};

type RepositoryGuidanceCacheFile = {
  version: typeof CACHE_VERSION;
  entries: Record<string, PersistedEntry>;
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

    return {
      sha: entry.sha,
      analyzerVersion: entry.analyzerVersion,
      analyzerIdentity: entry.analyzerIdentity,
      analyzedAt: entry.analyzedAt,
      instructions: entry.instructions.map(({ instruction }) => ({ instruction })),
    };
  }

  async put(repositoryKey: string, entry: RepositoryGuidanceCacheEntry): Promise<void> {
    const operation = this.saveQueue.then(async () => {
      const cache = await this.load();

      cache.entries[repositoryKey] = {
        source: AGENTS_FILE_NAME,
        ...entry,
        instructions: entry.instructions.map(({ instruction }) => ({ source: AGENTS_FILE_NAME, instruction })),
      };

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
    const file = this.filePath();
    const directory = path.dirname(file);
    const temporary = `${file}.${randomUUID()}.tmp`;

    await fs.mkdir(directory, { recursive: true });

    try {
      await fs.writeFile(temporary, JSON.stringify(cache, null, 2), 'utf8');
      await fs.rename(temporary, file);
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

  const candidate = value as {
    version?: unknown;
    entries?: unknown;
  };

  if (
    candidate.version !== CACHE_VERSION ||
    !candidate.entries ||
    typeof candidate.entries !== 'object' ||
    Array.isArray(candidate.entries)
  ) {
    return false;
  }

  return Object.values(candidate.entries).every(isCacheEntry);
}

function isCacheEntry(value: unknown): value is PersistedEntry {
  if (!value || typeof value !== 'object') {
    return false;
  }

  const candidate = value as {
    source?: unknown;
    sha?: unknown;
    analyzerVersion?: unknown;
    analyzerIdentity?: unknown;
    analyzedAt?: unknown;
    instructions?: unknown;
  };

  return (
    candidate.source === AGENTS_FILE_NAME &&
    isSha256(candidate.sha) &&
    typeof candidate.analyzerVersion === 'string' &&
    candidate.analyzerVersion.length > 0 &&
    typeof candidate.analyzerIdentity === 'string' &&
    candidate.analyzerIdentity.length > 0 &&
    typeof candidate.analyzedAt === 'string' &&
    Array.isArray(candidate.instructions) &&
    candidate.instructions.every(isCachedInstruction)
  );
}

function isCachedInstruction(value: unknown): boolean {
  if (!value || typeof value !== 'object') {
    return false;
  }

  const candidate = value as {
    source?: unknown;
    instruction?: unknown;
  };

  return candidate.source === AGENTS_FILE_NAME && createRepositoryInstruction(candidate.instruction) !== undefined;
}

function isSha256(value: unknown): value is string {
  return typeof value === 'string' && /^[0-9a-f]{64}$/.test(value);
}
