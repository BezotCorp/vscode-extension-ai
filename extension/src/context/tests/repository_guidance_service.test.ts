import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../tools/tests/support/fake_vscode')).fakeVscode);

import { openFolder } from '../../tools/tests/support/fake_vscode';
import { RepositoryGuidanceService } from '../repository_guidance_service';
import type { RepositoryInstructionAnalyzer } from '../repository_instruction_analyzer';

let root: string;
let storage: string;

describe('RepositoryGuidanceService', () => {
  beforeEach(async () => {
    root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'bezotcorp-guidance-repository-')));
    storage = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'bezotcorp-guidance-storage-')));

    openFolder(root);
  });

  afterEach(async () => {
    await fs.rm(root, { recursive: true, force: true });
    await fs.rm(storage, { recursive: true, force: true });
  });

  it('does not invent instructions when AGENTS.md is absent', async () => {
    const context = await new RepositoryGuidanceService(storage).collect();

    expect(context).toEqual({ root });
  });

  it('gives the model the raw AGENTS.md when no neural analyzer is configured', async () => {
    await fs.writeFile(
      path.join(root, 'AGENTS.md'),
      'Commits must use feat:, fix: or chore:.\nDo not edit generated files.\n',
    );

    const context = await new RepositoryGuidanceService(storage).collect();

    expect(context?.instructions).toMatchObject({
      source: 'AGENTS.md',
      state: 'raw',
      analysisUnavailable: false,
      content: 'Commits must use feat:, fix: or chore:.\nDo not edit generated files.\n',
    });
    expect(context?.instructions?.sha).toMatch(/^[0-9a-f]{64}$/);
  });

  it('uses a neural interpretation when the analyzer succeeds', async () => {
    const analyzer = makeAnalyzer();

    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Only feat, fix and chore commits.');

    const context = await new RepositoryGuidanceService(storage, analyzer).collect();

    expect(analyzer.analyze).toHaveBeenCalledTimes(1);
    expect(context?.instructions).toMatchObject({
      source: 'AGENTS.md',
      state: 'analyzed',
      instructions: [
        {
          source: 'AGENTS.md',
          instruction: 'Commit messages must use feat:, fix: or chore:.',
        },
      ],
    });
  });

  it('reuses the cached interpretation while AGENTS.md and the analyzer version are unchanged', async () => {
    const first = makeAnalyzer();

    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Only feat, fix and chore commits.');

    await new RepositoryGuidanceService(storage, first).collect();

    expect(first.analyze).toHaveBeenCalledTimes(1);

    const second = makeAnalyzer();

    const context = await new RepositoryGuidanceService(storage, second).collect();

    expect(second.analyze).not.toHaveBeenCalled();
    expect(context?.instructions?.state).toBe('analyzed');
  });

  it('reanalyzes when AGENTS.md changes', async () => {
    const analyzer = makeAnalyzer();

    await fs.writeFile(path.join(root, 'AGENTS.md'), 'First version.');
    await new RepositoryGuidanceService(storage, analyzer).collect();

    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Second version.');
    await new RepositoryGuidanceService(storage, analyzer).collect();

    expect(analyzer.analyze).toHaveBeenCalledTimes(2);
  });

  it('reanalyzes when the analyzer contract changes', async () => {
    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Repository rules.');

    const first = makeAnalyzer('1');
    await new RepositoryGuidanceService(storage, first).collect();

    const second = makeAnalyzer('2');
    await new RepositoryGuidanceService(storage, second).collect();

    expect(second.analyze).toHaveBeenCalledTimes(1);
  });

  it('does not invalidate a valid interpretation only because model provenance changes', async () => {
    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Repository rules.');

    const first = makeAnalyzer('1', 'ollama:http://one:model-a');
    await new RepositoryGuidanceService(storage, first).collect();

    const second = makeAnalyzer('1', 'ollama:http://two:model-b');
    const context = await new RepositoryGuidanceService(storage, second).collect();

    expect(second.analyze).not.toHaveBeenCalled();
    expect(context?.instructions?.state).toBe('analyzed');
  });

  it('falls back to the complete raw file when neural analysis fails', async () => {
    const analyzer: RepositoryInstructionAnalyzer = {
      version: '1',
      analyze: vi.fn(async () => {
        throw new Error('model unavailable');
      }),
    };

    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Never edit generated files.');

    const context = await new RepositoryGuidanceService(storage, analyzer).collect();

    expect(context?.instructions).toMatchObject({
      source: 'AGENTS.md',
      state: 'raw',
      analysisUnavailable: true,
      content: 'Never edit generated files.',
    });
  });
});

function makeAnalyzer(
  version = '1',
  identity?: string,
): RepositoryInstructionAnalyzer & {
  analyze: ReturnType<typeof vi.fn>;
} {
  return {
    version,
    ...(identity ? { identity } : {}),
    analyze: vi.fn(async () => ({
      instructions: [
        {
          source: 'AGENTS.md' as const,
          instruction: 'Commit messages must use feat:, fix: or chore:.',
        },
      ],
    })),
  };
}
