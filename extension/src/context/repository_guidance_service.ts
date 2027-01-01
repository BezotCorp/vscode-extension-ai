import * as path from 'node:path';
import * as vscode from 'vscode';

import { isProtectedLocalDocument } from '../permissions/protected_resources';
import { resolvePath, sha256Hex } from '../workspace';
import type { RepositoryContext } from './repository_context';
import { collectRepositoryContext } from './repository_guidance';
import type { RepositoryGuidanceCache } from './repository_guidance_cache';
import { AGENTS_FILE_NAME } from './repository_instruction';
import type { RepositoryInstructionAnalyzer } from './repository_instruction_analyzer';
import type { RepositoryInstructionContext } from './repository_instruction_context';

export class RepositoryGuidanceService {
  constructor(
    private readonly cache: RepositoryGuidanceCache,
    private readonly analyzer?: RepositoryInstructionAnalyzer,
  ) {}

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
    let bytes: Uint8Array;

    try {
      // Read without anyone asking: only an unprotected file that really lies inside the window qualifies, so a
      // link cannot bring anything else into the prompt.
      const requested = path.join(repositoryRoot, AGENTS_FILE_NAME);
      const resolved = await resolvePath(requested);

      if (!resolved.insideCurrentWindow || isProtectedLocalDocument(requested) !== undefined) {
        return undefined;
      }

      bytes = await vscode.workspace.fs.readFile(resolved.uri);
    } catch (error) {
      if (!isFileNotFound(error)) {
        console.error(`BezotCorp AI: failed to read ${AGENTS_FILE_NAME}: ${String(error)}`);
      }

      return undefined;
    }

    const sha = sha256Hex(bytes);
    const content = Buffer.from(bytes).toString('utf8');

    if (!this.analyzer) {
      return rawInstructions(sha, content, false);
    }

    const repositoryKey = sha256Hex(Buffer.from(path.resolve(repositoryRoot), 'utf8'));

    try {
      const cached = await this.cache.get(repositoryKey, sha, this.analyzer.version, this.analyzer.identity);

      if (cached) {
        return { state: 'analyzed', sha, instructions: cached.instructions };
      }

      const { instructions } = await this.analyzer.analyze({ repositoryRoot, content }, signal);

      await this.cache.put(repositoryKey, {
        sha,
        analyzerVersion: this.analyzer.version,
        analyzerIdentity: this.analyzer.identity,
        analyzedAt: new Date().toISOString(),
        instructions,
      });

      return { state: 'analyzed', sha, instructions };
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
