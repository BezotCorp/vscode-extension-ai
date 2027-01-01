import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../support/fake_vscode')).fakeVscode);

import { RepositoryGuidanceCache } from '../../../src/context/repository_guidance_cache';
import { RepositoryGuidanceService } from '../../../src/context/repository_guidance_service';
import type { RepositoryInstructionAnalyzer } from '../../../src/context/repository_instruction_analyzer';
import { openFolder } from '../../support/fake_vscode';
import { prepareTestEnvironment } from '../../support/test_environment';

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

  it.skipIf(process.platform === 'win32').each(['../outside/notes.md', '.ssh/notes.md'])(
    'does not read AGENTS.md through a link to %s',
    async (target) => {
      const environment = await prepareTestEnvironment('context', 'linked-instructions');

      try {
        const folder = path.join(environment, 'ws');

        await fs.symlink(target, path.join(folder, 'AGENTS.md'));
        openFolder(folder);

        const context = await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage)).collect();

        expect(context).toEqual({ root: folder });
      } finally {
        await fs.rm(environment, { recursive: true, force: true });
      }
    },
  );

  it('does not invent instructions when AGENTS.md is absent', async () => {
    const context = await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage)).collect();

    expect(context).toEqual({ root });
  });

  it('gives the model the raw AGENTS.md when no neural analyzer is configured', async () => {
    await fs.writeFile(
      path.join(root, 'AGENTS.md'),
      'Commits must use feat:, fix: or chore:.\nDo not edit generated files.\n',
    );

    const context = await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage)).collect();

    expect(context?.instructions).toMatchObject({
      state: 'raw',
      analysisUnavailable: false,
      content: 'Commits must use feat:, fix: or chore:.\nDo not edit generated files.\n',
    });
    expect(context?.instructions?.sha).toMatch(/^[0-9a-f]{64}$/);
  });

  it('accepts an empty neural instruction set for an empty AGENTS.md', async () => {
    const analyzer = makeAnalyzerWithInstructions([]);

    await fs.writeFile(path.join(root, 'AGENTS.md'), '');

    const context = await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), analyzer).collect();

    expect(analyzer.analyze).toHaveBeenCalledTimes(1);
    expect(context?.instructions).toMatchObject({
      state: 'analyzed',
      instructions: [],
    });
  });

  it('does not invent instructions when a non-empty AGENTS.md legitimately analyzes to none', async () => {
    const analyzer = makeAnalyzerWithInstructions([]);

    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Project background only.');

    const context = await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), analyzer).collect();

    expect(analyzer.analyze).toHaveBeenCalledTimes(1);
    expect(context?.instructions).toMatchObject({
      state: 'analyzed',
      instructions: [],
    });
  });

  it('uses a neural interpretation when the analyzer succeeds', async () => {
    const analyzer = makeAnalyzer();

    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Only feat, fix and chore commits.');

    const context = await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), analyzer).collect();

    expect(analyzer.analyze).toHaveBeenCalledTimes(1);
    expect(context?.instructions).toMatchObject({
      state: 'analyzed',
      instructions: [
        {
          instruction: 'Commit messages must use feat:, fix: or chore:.',
        },
      ],
    });
  });

  it('reuses the cached interpretation while AGENTS.md and the analyzer version are unchanged', async () => {
    const first = makeAnalyzer();

    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Only feat, fix and chore commits.');

    await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), first).collect();

    expect(first.analyze).toHaveBeenCalledTimes(1);

    const second = makeAnalyzer();

    const context = await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), second).collect();

    expect(second.analyze).not.toHaveBeenCalled();
    expect(context?.instructions?.state).toBe('analyzed');
  });

  it('reanalyzes when AGENTS.md changes', async () => {
    const analyzer = makeAnalyzer();

    await fs.writeFile(path.join(root, 'AGENTS.md'), 'First version.');
    await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), analyzer).collect();

    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Second version.');
    await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), analyzer).collect();

    expect(analyzer.analyze).toHaveBeenCalledTimes(2);
  });

  it('reanalyzes when the analyzer contract changes', async () => {
    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Repository rules.');

    const first = makeAnalyzer('1');
    await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), first).collect();

    const second = makeAnalyzer('2');
    await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), second).collect();

    expect(second.analyze).toHaveBeenCalledTimes(1);
  });

  it('reanalyzes when the analysis model identity changes', async () => {
    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Repository rules.');

    const first = makeAnalyzer('1', 'ollama:http://one:model-a');
    await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), first).collect();

    const second = makeAnalyzer('1', 'ollama:http://two:model-b');
    const context = await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), second).collect();

    expect(second.analyze).toHaveBeenCalledTimes(1);
    expect(context?.instructions?.state).toBe('analyzed');
  });

  it('propagates an analysis failure when the generation is cancelled', async () => {
    const controller = new AbortController();
    const failure = new Error('analysis aborted');
    const analyzer: RepositoryInstructionAnalyzer = {
      version: '1',
      identity: 'test:model',
      analyze: vi.fn(async (_request, signal) => {
        expect(signal).toBe(controller.signal);
        controller.abort();
        throw failure;
      }),
    };

    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Repository rules.');

    await expect(
      new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), analyzer).collect(controller.signal),
    ).rejects.toBe(failure);
  });

  it('falls back to the complete raw file when neural analysis fails', async () => {
    const analyzer: RepositoryInstructionAnalyzer = {
      version: '1',
      identity: 'test:model',
      analyze: vi.fn(async () => {
        throw new Error('model unavailable');
      }),
    };

    await fs.writeFile(path.join(root, 'AGENTS.md'), 'Never edit generated files.');

    const context = await new RepositoryGuidanceService(new RepositoryGuidanceCache(storage), analyzer).collect();

    expect(context?.instructions).toMatchObject({
      state: 'raw',
      analysisUnavailable: true,
      content: 'Never edit generated files.',
    });
  });
});

function makeAnalyzerWithInstructions(instructions: { instruction: string }[]): RepositoryInstructionAnalyzer & {
  analyze: ReturnType<typeof vi.fn>;
} {
  return {
    version: '1',
    identity: 'test:model',
    analyze: vi.fn(async () => ({ instructions })),
  };
}

function makeAnalyzer(
  version = '1',
  identity = 'test:model',
): RepositoryInstructionAnalyzer & {
  analyze: ReturnType<typeof vi.fn>;
} {
  return {
    version,
    identity,
    analyze: vi.fn(async () => ({
      instructions: [
        {
          instruction: 'Commit messages must use feat:, fix: or chore:.',
        },
      ],
    })),
  };
}
