import type { RepositoryCapability } from './repository_capability';
import type { RepositoryInstructionContext } from './repository_instruction_context';

export type RepositoryContext = {
  root: string;
  hooks?: {
    declared: boolean;
    active: boolean;
    installationAvailable?: boolean;
  };
  capabilities?: RepositoryCapability[];
  instructions?: RepositoryInstructionContext;
};
