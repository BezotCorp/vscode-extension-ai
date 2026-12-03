import type { RepositoryInstructionAnalysis } from './repository_instruction_analysis';

export type RepositoryInstructionAnalysisRequest = {
  repositoryRoot: string;
  source: 'AGENTS.md';
  content: string;
};

export interface RepositoryInstructionAnalyzer {
  readonly version: string;
  readonly identity?: string;

  analyze(request: RepositoryInstructionAnalysisRequest, signal?: AbortSignal): Promise<RepositoryInstructionAnalysis>;
}
