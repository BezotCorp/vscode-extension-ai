import type { NodeContext } from './node_project';

type CodeTarget = {
  absolute: string;
  display: string;
  isDirectory: boolean;
};

export type CodePathPlan =
  | (CodeTarget & { kind: 'node'; node: NodeContext })
  | (CodeTarget & {
      kind: 'rust';
      metadataDirectory: string;
      // The nearest directory declaring a Cargo package: what a command would act on, possibly above the request.
      packageRoot?: string;
      fallbackMessage?: string;
    });
