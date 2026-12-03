export type RepositoryContext = {
  root: string;
  hooks?: {
    declared: boolean;
    active: boolean;
    effects?: string[];
    installationAvailable?: boolean;
  };
};
