import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../../support/fake_vscode')).fakeVscode);

import { MAX_PATHS } from '../../../../../src/tools/local/git/git_argument_constants';
import { readRepositoryPaths } from '../../../../../src/tools/local/git/git_arguments';
import { openFolder } from '../../../../support/fake_vscode';

describe('readRepositoryPaths', () => {
  let base: string;
  let repository: string;

  beforeEach(async () => {
    base = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'bezotcorp-gitargs-')));
    repository = path.join(base, 'repo');
    await fs.mkdir(repository);
    openFolder(repository);
  });

  afterEach(async () => {
    await fs.rm(base, { recursive: true, force: true });
  });

  it('turns paths into absolute paths and literal pathspecs relative to the repository', async () => {
    const paths = await readRepositoryPaths({ paths: ['src/a.ts', '.'] }, 'paths', repository, true);

    expect(paths).toEqual({
      absolute: [path.join(repository, 'src', 'a.ts'), repository],
      pathspecs: [':(literal)src/a.ts', ':(literal).'],
    });
  });

  it('accepts a single path given as a string', async () => {
    expect(await readRepositoryPaths({ paths: 'a.ts' }, 'paths', repository, true)).toMatchObject({
      pathspecs: [':(literal)a.ts'],
    });
  });

  it('may be empty when paths are optional, and refuses it when they are required', async () => {
    expect(await readRepositoryPaths({}, 'paths', repository, false)).toEqual({ absolute: [], pathspecs: [] });
    expect(await readRepositoryPaths({ paths: [] }, 'paths', repository, true)).toBeInstanceOf(Error);
  });

  it('refuses a path outside the repository', async () => {
    const outside = await readRepositoryPaths({ paths: ['../elsewhere'] }, 'paths', repository, true);

    expect(outside).toBeInstanceOf(Error);
    expect((outside as Error).message).toContain('outside the repository');
    expect(await readRepositoryPaths({ paths: [base] }, 'paths', repository, true)).toBeInstanceOf(Error);
  });

  it('keeps a pathspec literal, so a name that looks like a magic pathspec is just a name', async () => {
    const paths = await readRepositoryPaths({ paths: [':(top)x', '*.ts'] }, 'paths', repository, true);

    expect((paths as { pathspecs: string[] }).pathspecs).toEqual([':(literal):(top)x', ':(literal)*.ts']);
  });

  it('refuses too many paths, and invalid entries', async () => {
    const many = Array.from({ length: MAX_PATHS + 1 }, (_, index) => `f${index}`);

    expect(await readRepositoryPaths({ paths: many }, 'paths', repository, true)).toBeInstanceOf(Error);

    for (const bad of [3, '', '   ', 'a\u0000b', 'x'.repeat(501)]) {
      expect(await readRepositoryPaths({ paths: [bad] }, 'paths', repository, true)).toBeInstanceOf(Error);
    }
  });

  it('refuses a resource that is not a filesystem path', async () => {
    const result = await readRepositoryPaths({ paths: ['vscode-vfs://github/o/r/a.ts'] }, 'paths', repository, true);

    expect((result as Error).message).toContain('not available to git');
  });
});
