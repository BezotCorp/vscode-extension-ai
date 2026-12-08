import { baseEnvironment } from '../../base_environment';
import { runProcess } from '../process/run_process_common';

const CARGO_CHECK_TIMEOUT_MS = 120_000;

export function runCargoCheck(manifestPath: string, packageName: string, workspaceRoot: string, signal?: AbortSignal) {
  return runProcess({
    executable: 'cargo',
    args: [
      'check',
      '--manifest-path',
      manifestPath,
      '--package',
      packageName,
      '--message-format=json',
      '--color=never',
    ],
    cwd: workspaceRoot,
    timeoutMs: CARGO_CHECK_TIMEOUT_MS,
    signal,
    env: {
      ...baseEnvironment(['CARGO_HOME', 'RUSTUP_HOME', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER']),
      CARGO_TERM_COLOR: 'never',
    },
  });
}
