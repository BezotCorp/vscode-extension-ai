import type { ProcessIsolationMode } from './process_isolation_mode';

export type ProcessIsolation = {
  mode: ProcessIsolationMode;
  workspace: string;
};
