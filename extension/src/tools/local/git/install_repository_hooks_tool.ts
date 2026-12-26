import * as path from 'node:path';
import * as vscode from 'vscode';

import { getWorkspaceRoots } from '../../../workspace';
import type { Tool, ToolAccessGuard, ToolExecutionContext, ToolExecutionResult } from '../..';
import { baseEnvironment } from '../../base_environment';
import { toolFailure, toolSuccess } from '../../tool_result';
import { runProcess } from '../process/run_process_common';

const INSTALL_TIMEOUT_MS = 30_000;

export class InstallRepositoryHooksTool implements Tool {
  readonly id = 'install_repository_hooks';
  readonly name = 'Install Repository Hooks';
  readonly permissionDefault = 'ask' as const;
  readonly requiresTrust = true;
  readonly readOnlyCompatible = false;
  readonly description =
    'Activates the Git hooks explicitly provided by the repository. Use this when repository hooks are declared but inactive. The repository installation mechanism may execute project-controlled code, so the user must authorize it.';
  readonly parameters = {
    type: 'object' as const,
    properties: {},
  };

  constructor(private readonly accessGuard: ToolAccessGuard) {}

  async execute(_input: unknown, context?: ToolExecutionContext): Promise<ToolExecutionResult> {
    const roots = getWorkspaceRoots().filter((root) => root.scheme === 'file');

    if (roots.length === 0) {
      return toolFailure('error', this.id, undefined, {
        reason: 'no_workspace',
        message: 'No filesystem-backed workspace folder is open.',
        executed: false,
        retryable: false,
      });
    }

    if (roots.length > 1) {
      return toolFailure('error', this.id, undefined, {
        reason: 'ambiguous_workspace',
        message: 'Several workspace folders are open, so the repository whose hooks should be installed is ambiguous.',
        executed: false,
        retryable: true,
      });
    }

    const repository = roots[0].fsPath;
    const installer = path.join(repository, '.githooks', 'install');

    if (!(await isFile(vscode.Uri.file(installer)))) {
      return toolFailure('error', this.id, repository, {
        reason: 'hooks_not_declared',
        message: 'This repository does not provide the expected .githooks/install mechanism.',
        executed: false,
        retryable: false,
      });
    }

    if (await hooksAreActive(repository, context?.signal)) {
      return toolSuccess(this.id, repository, {
        message: 'Repository hooks are already active.',
        details: { active: true },
      });
    }

    await this.accessGuard.authorize(
      {
        tool: this,
        action: `install the repository hooks in ${repository}`,
        actionLabel: `Install repository hooks in ${repository}`,
        resources: [
          {
            path: repository,
            isDirectory: true,
            boundary: {
              kind: 'currentWindow' as const,
              root: repository,
            },
          },
        ],
        detail:
          'The repository-provided hook installer will run. Installing hooks allows repository-controlled code to run automatically during later Git operations.',
      },
      context?.signal,
    );

    const run = await runProcess({
      executable: installer,
      args: [],
      cwd: repository,
      env: baseEnvironment(),
      timeoutMs: INSTALL_TIMEOUT_MS,
      signal: context?.signal,
    });

    if (!run.started) {
      return toolFailure(run.aborted ? 'cancelled' : 'error', this.id, repository, {
        reason: run.aborted ? 'cancelled_by_user' : 'installer_failed_to_start',
        message: run.aborted
          ? 'Hook installation was cancelled before the installer started.'
          : `The repository hook installer could not start: ${run.spawnError?.message ?? 'unknown error'}`,
        executed: false,
        retryable: !run.aborted,
      });
    }

    if (run.aborted || run.timedOut || run.terminatedBySignal) {
      return toolFailure(run.aborted ? 'cancelled' : 'interrupted', this.id, repository, {
        reason: run.aborted ? 'cancelled_by_user' : run.timedOut ? 'timeout' : 'terminated_by_signal',
        message: 'Hook installation did not complete. The repository hook state must not be assumed.',
        executed: true,
        retryable: false,
        content: output(run.stdout, run.stderr),
      });
    }

    if (run.exitCode !== 0) {
      return toolFailure('error', this.id, repository, {
        reason: 'installer_failed',
        message: `The repository hook installer exited with code ${run.exitCode}.`,
        executed: true,
        retryable: false,
        content: output(run.stdout, run.stderr),
      });
    }

    if (!(await hooksAreActive(repository, context?.signal))) {
      return toolFailure('error', this.id, repository, {
        reason: 'installation_not_effective',
        message: 'The hook installer completed successfully, but the repository hooks are still not active.',
        executed: true,
        retryable: false,
        content: output(run.stdout, run.stderr),
      });
    }

    return toolSuccess(this.id, repository, {
      message: 'Repository hooks were installed and verified as active.',
      content: output(run.stdout, run.stderr),
      details: { active: true },
    });
  }
}

async function hooksAreActive(repository: string, signal?: AbortSignal): Promise<boolean> {
  const run = await runProcess({
    executable: 'git',
    args: ['-c', 'core.pager=cat', 'config', '--local', '--get', 'core.hooksPath'],
    cwd: repository,
    env: baseEnvironment(),
    timeoutMs: 5_000,
    signal,
  });

  return (
    run.started &&
    run.exitCode === 0 &&
    samePath(path.resolve(repository, run.stdout.trim()), path.join(repository, '.githooks'))
  );
}

async function isFile(uri: vscode.Uri): Promise<boolean> {
  try {
    const stat = await vscode.workspace.fs.stat(uri);

    return Boolean(stat.type & vscode.FileType.File);
  } catch {
    return false;
  }
}

function samePath(left: string, right: string): boolean {
  return path.normalize(left) === path.normalize(right);
}

function output(stdout: string, stderr: string): string | undefined {
  const value = [stdout.trim(), stderr.trim() && `[stderr]\n${stderr.trim()}`].filter(Boolean).join('\n');

  return value || undefined;
}
