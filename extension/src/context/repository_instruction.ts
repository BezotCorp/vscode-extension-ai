// The only instruction file read from a repository.
export const AGENTS_FILE_NAME = 'AGENTS.md';

// One operational rule extracted from that file. Always a non-empty, trimmed sentence.
export type RepositoryInstruction = {
  instruction: string;
};

export function createRepositoryInstruction(value: unknown): RepositoryInstruction | undefined {
  const instruction = typeof value === 'string' ? value.trim() : '';

  return instruction ? { instruction } : undefined;
}
