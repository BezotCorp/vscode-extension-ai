import type { RepositoryInstruction } from './repository_instruction';

export type RepositoryInstructionContext =
  | {
      state: 'analyzed';
      sha: string;
      instructions: RepositoryInstruction[];
    }
  | {
      state: 'raw';
      sha: string;
      content: string;
      analysisUnavailable: boolean;
    };
