import * as fs from 'node:fs/promises';
import * as path from 'node:path';
import { t } from '../../../i18n';
import { getWorkspaceRoots } from '../../../workspace';
import { baseEnvironment } from '../../base_environment';
import type { Tool } from '../../tool';
import type { ToolAccessGuard } from '../../tool_access_guard';
import type { ToolExecutionContext } from '../../tool_execution_context';
import type { ToolExecutionResult } from '../../tool_execution_result';
import { readNumberArg, readStringArg } from '../../tool_input';
import { toolFailure, toolSuccess } from '../../tool_result';
import { getProcessIsolationMode } from './process_isolation_setting';
import { processManager } from './process_manager';
import { runProcess } from './run_process';

export class ExecuteCommandTool implements Tool {
  readonly id: string;
  readonly name: string;
  readonly permissionDefault = 'ask' as const;
  readonly readOnlyCompatible = false;
  readonly requiresTrust = true;

  readonly description: string;

  readonly parameters = {
    type: 'object' as const,
    properties: {
      executable: {
        type: 'string',
        description: 'Program to execute.',
      },
      args: {
        type: 'array',
        items: { type: 'string' },
        description: 'Arguments passed directly to the program.',
      },
      folder: {
        type: 'string',
        description: 'Name of an open workspace folder.',
      },
      working_directory: {
        type: 'string',
        description: 'Directory relative to the selected workspace folder.',
      },
      timeout_ms: {
        type: 'number',
        description: 'Execution timeout in milliseconds. Background processes support up to 24 hours.',
      },
    },
    required: ['executable'],
  };

  constructor(
    private readonly accessGuard: ToolAccessGuard,
    private readonly background = false,
  ) {
    this.id = background ? 'start_process' : 'execute_command';
    this.name = background ? 'Start Process' : 'Execute Command';
    this.description = background
      ? 'Starts a background program and returns a process ID for later inspection or stopping.'
      : 'Executes a program with explicit arguments and returns its output and exit status.';
  }

  private reject(message: string): ToolExecutionResult {
    return toolFailure('error', this.id, undefined, {
      reason: 'invalid_arguments',
      message,
      executed: false,
      retryable: true,
    });
  }

  async execute(input: unknown, context?: ToolExecutionContext): Promise<ToolExecutionResult> {
    const executable = readStringArg(input, 'executable');
    const folder = readStringArg(input, 'folder');
    const directory = readStringArg(input, 'working_directory') ?? '.';
    const timeoutMs = readNumberArg(input, 'timeout_ms') ?? (this.background ? 86400000 : 120000);
    const maxTimeout = this.background ? 86400000 : 600000;
    const rawArgs = (input as { args?: unknown }).args ?? [];

    if (
      !executable ||
      executable.includes('\0') ||
      !Array.isArray(rawArgs) ||
      rawArgs.some((arg) => typeof arg !== 'string' || arg.includes('\0'))
    ) {
      return this.reject('A valid executable and string arguments are required.');
    }

    const args = rawArgs as string[];

    if (timeoutMs < 1 || timeoutMs > maxTimeout) {
      return this.reject(`timeout_ms must be between 1 and ${maxTimeout}.`);
    }

    const roots = getWorkspaceRoots().filter((root) => root.scheme === 'file');
    const candidates = folder ? roots.filter((root) => path.basename(root.fsPath) === folder) : roots.slice(0, 1);
    const selected = candidates[0];

    if (!selected || candidates.length !== 1) {
      return this.reject('Select an unambiguous filesystem-backed workspace folder.');
    }

    if (path.isAbsolute(directory)) {
      return this.reject('working_directory must be relative to the workspace folder.');
    }

    let workspace: string;
    let cwd: string;

    try {
      workspace = await fs.realpath(selected.fsPath);
      cwd = await fs.realpath(path.resolve(workspace, directory));

      if (!(await fs.stat(cwd)).isDirectory()) {
        return this.reject('working_directory is not a directory.');
      }
    } catch {
      return this.reject('The requested working directory does not exist.');
    }

    const relative = path.relative(workspace, cwd);

    if (relative === '..' || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
      return this.reject('working_directory must remain inside the selected workspace.');
    }

    const isolationMode = getProcessIsolationMode();

    if (isolationMode !== 'disabled' && process.platform !== 'linux') {
      return toolFailure('error', this.id, cwd, {
        reason: 'isolation_unavailable',
        message: 'The configured process isolation is unavailable on this operating system.',
        executed: false,
        retryable: false,
      });
    }

    const command = JSON.stringify({
      executable,
      args,
      cwd,
      isolation: isolationMode,
    });

    const warning =
      isolationMode === 'disabled'
        ? t('dialog.processWarning')
        : isolationMode === 'workspaceOffline'
          ? t('dialog.processIsolationOffline')
          : t('dialog.processIsolationWorkspace');

    if (command.length > 8000) {
      return this.reject('The command is too long to present for authorization.');
    }

    await this.accessGuard.authorize(
      {
        tool: this,
        action: 'execute a program',
        actionLabel: t('action.process.execute'),
        resources: [
          {
            path: cwd,
            isDirectory: true,
            boundary: { kind: 'currentWindow', root: workspace },
          },
        ],
        effects: ['process:execute'],
        warning: `${warning}\n${command}`,
      },
      context?.signal,
    );

    const options = {
      executable,
      args,
      cwd,
      env: baseEnvironment(),
      isolation: {
        mode: isolationMode,
        workspace,
      },
      timeoutMs,
      signal: context?.signal,
    };

    if (this.background) {
      const entry = await processManager.start(options);

      if (entry.result && !entry.result.started) {
        return toolFailure('error', this.id, cwd, {
          reason: 'spawn_failed',
          message: entry.result.spawnError?.message ?? 'The process did not start.',
          executed: false,
          retryable: false,
        });
      }

      return toolSuccess(this.id, cwd, {
        details: {
          processId: entry.id,
          state: entry.state,
          timeoutMs,
        },
      });
    }

    const run = await runProcess(options);

    const content = [run.stdout, run.stderr ? `[stderr]\n${run.stderr}` : ''].filter(Boolean).join('\n');

    const details = {
      exitCode: run.exitCode,
      durationMs: run.durationMs,
      outputTruncated: run.truncated,
      terminatedBySignal: run.terminatedBySignal,
    };

    if (!run.started) {
      return toolFailure(run.aborted ? 'cancelled' : 'error', this.id, cwd, {
        reason: run.aborted ? 'cancelled_by_user' : 'spawn_failed',
        message: run.spawnError?.message ?? 'The program was not started.',
        executed: false,
        retryable: false,
      });
    }

    if (run.aborted || run.timedOut || run.terminatedBySignal) {
      return toolFailure(run.aborted ? 'cancelled' : 'interrupted', this.id, cwd, {
        reason: run.aborted ? 'cancelled_by_user' : run.timedOut ? 'timeout' : 'terminated_by_signal',
        message: 'Execution was interrupted. Inspect the actual state before repeating the command.',
        executed: true,
        retryable: false,
        content,
        details,
      });
    }

    if (run.exitCode !== 0) {
      return toolFailure('error', this.id, cwd, {
        reason: 'command_failed',
        message: `Program exited with code ${run.exitCode}.`,
        executed: true,
        retryable: false,
        content,
        details,
      });
    }

    return toolSuccess(this.id, cwd, { content, details });
  }
}
