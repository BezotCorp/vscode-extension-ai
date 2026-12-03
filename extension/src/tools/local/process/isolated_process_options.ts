import * as path from 'node:path';
import type { ProcessRunOptions } from './process_run_options';

export function isolatedProcessOptions(
  options: ProcessRunOptions,
  platform: NodeJS.Platform = process.platform,
): ProcessRunOptions {
  const isolation = options.isolation;

  if (!isolation || isolation.mode === 'disabled') {
    return options;
  }

  if (isolation.mode !== 'workspace' && isolation.mode !== 'workspaceOffline') {
    throw new Error('Unknown process isolation mode.');
  }

  if (platform !== 'linux') {
    throw new Error('Process isolation is not available on this operating system.');
  }

  const workspace = isolation.workspace;
  const relative = path.relative(workspace, options.cwd);

  if (
    !path.isAbsolute(workspace) ||
    !path.isAbsolute(options.cwd) ||
    relative === '..' ||
    relative.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relative)
  ) {
    throw new Error('Invalid isolated workspace or working directory.');
  }

  // Never expose the entire filesystem as a writable workspace.
  if (workspace === path.parse(workspace).root) {
    throw new Error('The filesystem root cannot be an isolated workspace.');
  }

  // Use a system-installed executable rather than one supplied by the
  // workspace or resolved through a workspace-controlled PATH.
  const args = [
    '--unshare-user',
    '--unshare-pid',
    '--unshare-ipc',
    '--unshare-uts',
    '--die-with-parent',
    '--cap-drop',
    'ALL',
    '--ro-bind',
    '/',
    '/',
    '--dev',
    '/dev',
    '--proc',
    '/proc',
    '--tmpfs',
    '/tmp',
    '--tmpfs',
    '/run',
    '--bind',
    workspace,
    workspace,
    '--chdir',
    options.cwd,
  ];

  if (isolation.mode === 'workspaceOffline') {
    args.push('--unshare-net');
  }

  args.push('--', options.executable, ...options.args);

  return {
    ...options,
    executable: '/usr/bin/bwrap',
    args,
    env: {
      ...options.env,
      TMPDIR: '/tmp',
    },
  };
}
