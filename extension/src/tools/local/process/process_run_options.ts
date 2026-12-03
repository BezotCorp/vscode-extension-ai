import type { ProcessIsolation } from './process_isolation';

export type ProcessRunOptions = {
  isolation?: ProcessIsolation;
  executable: string;
  args: string[];
  cwd: string;
  env: Record<string, string>;
  timeoutMs: number;
  signal?: AbortSignal;
  onStarted?: () => void;
  onOutput?: (stream: 'stdout' | 'stderr', chunk: string) => void;
};
