import type { RepositoryInstruction } from './repository_instruction';

export type RepositoryGuidanceCacheEntry = {
  sha: string;
  analyzerVersion: string;
  analyzerIdentity: string;
  analyzedAt: string;
  instructions: RepositoryInstruction[];
};
