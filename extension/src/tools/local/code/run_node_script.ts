import { baseEnvironment } from '../../base_environment';
import { runProcess } from '../process/run_process';
import type { NodeContext, NodePackageManager } from './node_project';

const NODE_CHECK_TIMEOUT_MS = 120_000;
const NODE_TEST_TIMEOUT_MS = 300_000;

export function runNodeCheck(context: NodeContext, script: string, signal?: AbortSignal) {
  return runNodeScript(context.packageManager, context.package.root, script, NODE_CHECK_TIMEOUT_MS, signal);
}

export function runNodeTest(context: NodeContext, script: string, signal?: AbortSignal) {
  return runNodeScript(context.packageManager, context.package.root, script, NODE_TEST_TIMEOUT_MS, signal);
}

function runNodeScript(
  manager: NodePackageManager,
  packageRoot: string,
  script: string,
  timeoutMs: number,
  signal?: AbortSignal,
) {
  const args = manager === 'pnpm' ? ['--dir', packageRoot, 'run', script] : ['--prefix', packageRoot, 'run', script];

  return runProcess({
    executable: manager,
    args,
    cwd: packageRoot,
    timeoutMs,
    signal,
    env: baseEnvironment(['COREPACK_HOME', 'NPM_CONFIG_CACHE', 'PNPM_HOME', 'XDG_CACHE_HOME']),
  });
}
