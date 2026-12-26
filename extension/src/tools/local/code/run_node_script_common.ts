import { baseEnvironment } from '../../base_environment';
import type { NodeContext } from './node_project';
import { runNodeScriptLinux } from './run_node_script_linux';
import { runNodeScriptWindows } from './run_node_script_windows';

const NODE_CHECK_TIMEOUT_MS = 120_000;
const NODE_TEST_TIMEOUT_MS = 300_000;

export function runNodeCheck(context: NodeContext, script: string, signal?: AbortSignal) {
  return runNodeScript(context, script, NODE_CHECK_TIMEOUT_MS, signal);
}

export function runNodeTest(context: NodeContext, script: string, signal?: AbortSignal) {
  return runNodeScript(context, script, NODE_TEST_TIMEOUT_MS, signal);
}

// The package is the working directory, so no path is passed as an argument: `script` is one of the fixed script
// names the code tools recognize.
export function runNodeScript(context: NodeContext, script: string, timeoutMs: number, signal?: AbortSignal) {
  const run = process.platform === 'win32' ? runNodeScriptWindows : runNodeScriptLinux;

  return run({
    executable: context.packageManager,
    args: ['run', script],
    cwd: context.package.root,
    timeoutMs,
    signal,
    env: baseEnvironment(['COREPACK_HOME', 'NPM_CONFIG_CACHE', 'PNPM_HOME', 'XDG_CACHE_HOME']),
  });
}
