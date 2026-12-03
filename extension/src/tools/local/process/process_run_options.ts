export type ProcessRunOptions = {
  executable: string;
  args: string[];
  cwd: string;
  env: Record<string, string>;
  timeoutMs: number;
  signal?: AbortSignal;
  onStarted?: () => void;
  onOutput?: (stream: 'stdout' | 'stderr', chunk: string) => void;
};
