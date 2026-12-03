import type { RepositoryCapability } from './repository_capability';

export type RepositoryContext = {
  root: string;
  hooks?: {
    declared: boolean;
    active: boolean;
    installationAvailable?: boolean;
  };
  capabilities?: RepositoryCapability[];
};
