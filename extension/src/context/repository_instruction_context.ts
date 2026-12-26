import type { RepositoryInstruction } from './repository_instruction';

export type RepositoryInstructionContext =
  | {
      source: 'AGENTS.md';
      state: 'analyzed';
      sha: string;
      instructions: RepositoryInstruction[];
    }
  | {
      source: 'AGENTS.md';
      state: 'raw';
      sha: string;
      content: string;
      analysisUnavailable: boolean;
    };
