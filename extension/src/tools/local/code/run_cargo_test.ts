import { baseEnvironment } from '../../base_environment';
import { runProcess } from '../process/run_process_common';

const CARGO_TEST_TIMEOUT_MS = 300_000;

export function runCargoTest(manifestPath: string, packageName: string, workspaceRoot: string, signal?: AbortSignal) {
  return runProcess({
    executable: 'cargo',
    args: [
      'test',
      '--manifest-path',
      manifestPath,
      '--package',
      packageName,
      '--no-fail-fast',
      '--message-format=json',
      '--color=never',
      '--',
      '--color=never',
    ],
    cwd: workspaceRoot,
    timeoutMs: CARGO_TEST_TIMEOUT_MS,
    signal,
    env: {
      ...baseEnvironment(['CARGO_HOME', 'RUSTUP_HOME', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER']),
      CARGO_TERM_COLOR: 'never',
    },
  });
}
