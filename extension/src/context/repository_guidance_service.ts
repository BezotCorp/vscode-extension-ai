import * as path from 'node:path';
import * as vscode from 'vscode';

import { sha256Hex } from '../workspace';
import type { RepositoryContext } from './repository_context';
import { collectRepositoryContext } from './repository_guidance';
import { RepositoryGuidanceCache } from './repository_guidance_cache';
import type { RepositoryInstruction } from './repository_instruction';
import type { RepositoryInstructionAnalyzer } from './repository_instruction_analyzer';
import type { RepositoryInstructionContext } from './repository_instruction_context';

const AGENTS_FILE_NAME = 'AGENTS.md';

export class RepositoryGuidanceService {
  private readonly cache: RepositoryGuidanceCache;

  constructor(
    storagePath: string,
    private readonly analyzer?: RepositoryInstructionAnalyzer,
  ) {
    this.cache = new RepositoryGuidanceCache(storagePath);
  }

  async collect(signal?: AbortSignal): Promise<RepositoryContext | undefined> {
    const repository = await collectRepositoryContext();

    if (!repository) {
      return undefined;
    }

    const instructions = await this.collectInstructions(repository.root, signal);

    return {
      ...repository,
      ...(instructions ? { instructions } : {}),
    };
  }

  private async collectInstructions(
    repositoryRoot: string,
    signal?: AbortSignal,
  ): Promise<RepositoryInstructionContext | undefined> {
    const uri = vscode.Uri.file(path.join(repositoryRoot, AGENTS_FILE_NAME));

    let bytes: Uint8Array;

    try {
      bytes = await vscode.workspace.fs.readFile(uri);
    } catch (error) {
      if (isFileNotFound(error)) {
        return undefined;
      }

      console.error(`BezotCorp AI: failed to read ${AGENTS_FILE_NAME}: ${String(error)}`);

      return undefined;
    }

    const sha = sha256Hex(bytes);
    const content = Buffer.from(bytes).toString('utf8');

    if (!this.analyzer) {
      return rawInstructions(sha, content, false);
    }

    const repositoryKey = sha256Hex(Buffer.from(path.resolve(repositoryRoot), 'utf8'));

    try {
      const cached = await this.cache.get(repositoryKey, sha, this.analyzer.version);

      if (cached) {
        return {
          source: AGENTS_FILE_NAME,
          state: 'analyzed',
          sha,
          instructions: cached.instructions,
        };
      }

      const analysis = await this.analyzer.analyze(
        {
          repositoryRoot,
          source: AGENTS_FILE_NAME,
          content,
        },
        signal,
      );

      const instructions = analysis.instructions
        .filter(
          (instruction) =>
            instruction.source === AGENTS_FILE_NAME &&
            typeof instruction.instruction === 'string' &&
            instruction.instruction.trim().length > 0,
        )
        .map(
          (instruction): RepositoryInstruction => ({
            source: AGENTS_FILE_NAME,
            instruction: instruction.instruction.trim(),
          }),
        );

      await this.cache.put(repositoryKey, {
        source: AGENTS_FILE_NAME,
        sha,
        analyzerVersion: this.analyzer.version,
        ...(this.analyzer.identity ? { analyzerIdentity: this.analyzer.identity } : {}),
        analyzedAt: new Date().toISOString(),
        instructions,
      });

      return {
        source: AGENTS_FILE_NAME,
        state: 'analyzed',
        sha,
        instructions,
      };
    } catch (error) {
      if (signal?.aborted) {
        throw error;
      }

      console.error(`BezotCorp AI: ${AGENTS_FILE_NAME} analysis unavailable: ${String(error)}`);

      return rawInstructions(sha, content, true);
    }
  }
}

function rawInstructions(sha: string, content: string, analysisUnavailable: boolean): RepositoryInstructionContext {
  return {
    source: AGENTS_FILE_NAME,
    state: 'raw',
    sha,
    content,
    analysisUnavailable,
  };
}

function isFileNotFound(error: unknown): boolean {
  const code = (error as { code?: unknown } | null)?.code;

  return code === 'FileNotFound' || code === 'ENOENT';
}
