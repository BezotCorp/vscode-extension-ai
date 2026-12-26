export type RepositoryCapabilityKind = 'format' | 'validate' | 'test';

export type RepositoryAutomationTrigger = 'pre-commit' | 'pre-push';

export type RepositoryCapability = {
  kind: RepositoryCapabilityKind;
  source: string;
  management?: 'repository';
  automation?: {
    trigger: RepositoryAutomationTrigger;
    active: boolean;
  };
};
