import type { RepositoryInstruction } from './repository_instruction';

export type RepositoryGuidanceCacheEntry = {
  source: 'AGENTS.md';
  sha: string;
  analyzerVersion: string;
  analyzerIdentity?: string;
  analyzedAt: string;
  instructions: RepositoryInstruction[];
};
