import type { BoundedText } from './bounded_text';
import type { ProcessRunResult } from './process_run_result';

export type ManagedProcess = {
  id: string;
  executable: string;
  args: string[];
  cwd: string;
  startedAt: number;
  state: 'starting' | 'running' | 'stopping' | 'finished';
  controller: AbortController;
  stdout: BoundedText;
  stderr: BoundedText;
  completion?: Promise<ProcessRunResult>;
  result?: ProcessRunResult;
};
