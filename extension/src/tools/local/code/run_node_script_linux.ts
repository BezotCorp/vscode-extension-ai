import type { ProcessRunOptions } from '../process/process_run_options';
import { runProcess } from '../process/run_process_common';

// Also used on macOS: npm and pnpm can be started directly.
export function runNodeScriptLinux(options: ProcessRunOptions) {
  return runProcess(options);
}
