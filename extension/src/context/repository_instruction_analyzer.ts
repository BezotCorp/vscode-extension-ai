import type { RepositoryInstructionAnalysis } from './repository_instruction_analysis';

export type RepositoryInstructionAnalysisRequest = {
  repositoryRoot: string;
  content: string;
};

export interface RepositoryInstructionAnalyzer {
  readonly version: string;
  readonly identity: string;

  analyze(request: RepositoryInstructionAnalysisRequest, signal?: AbortSignal): Promise<RepositoryInstructionAnalysis>;
}
