import * as path from 'node:path';
import { t } from '../../../i18n';
import { getWorkspaceRoots, resolvePath, truncateText } from '../../../workspace';
import type { SecurityService, Tool, ToolExecutionContext, ToolExecutionResult, ToolParametersSchema } from '../..';
import { readStringArg } from '../../tool_input';
import { toolFailure, toolSuccess } from '../../tool_result';
import type { GitPlan } from './git_plan';
import type { GitRunResult } from './git_run_result';
import { DEFAULT_TIMEOUT_MS } from './git_timeouts';
import { runGit } from './run_git';

// Common part of the git tools. A tool states its command and validates its parameters in plan(); this class
// resolves the repository, asks for the permission, runs git and turns the outcome into a result the model can act on.
export abstract class GitTool implements Tool {
  abstract readonly id: string;
  abstract readonly name: string;
  abstract readonly description: string;
  abstract readonly parameters: ToolParametersSchema;
  abstract readonly readOnlyCompatible: boolean;
  abstract readonly permissionDefault: 'allow' | 'ask';
  // git can run programs named by a repository's own configuration and hooks: never in an untrusted workspace.
  readonly requiresTrust = true;

  constructor(protected readonly accessGuard: SecurityService) {}

  // The command to run, or a failure result when the parameters are not valid.
  protected abstract plan(
    input: unknown,
    repository: string,
    signal?: AbortSignal,
  ): Promise<GitPlan | ToolExecutionResult>;

  protected reject(message: string): ToolExecutionResult {
    return toolFailure('error', this.id, undefined, {
      reason: 'invalid_arguments',
      message,
      executed: false,
      retryable: true,
    });
  }

  async execute(input: unknown, context?: ToolExecutionContext): Promise<ToolExecutionResult> {
    const selected = this.resolveRepository(readStringArg(input, 'folder'));

    if (typeof selected !== 'string') {
      return selected;
    }

    const folder = (await resolvePath(selected)).uri.fsPath;
    const plan = await this.plan(input, folder, context?.signal);

    if (!('args' in plan)) {
      return plan;
    }

    // The window may be open below the top of the repository: git then reads and writes above the folder.
    const root = await this.repositoryRoot(folder, context?.signal);

    if (typeof root !== 'string') {
      return root;
    }

    const repository = root;
    const directories = [...new Set([repository, folder])];

    const authorization = await this.accessGuard.authorize(
      {
        tool: this,
        action: plan.action ?? `run ${this.name} in ${repository}`,
        actionLabel: plan.actionLabel ?? t('action.git.run', { tool: this.name, repository }),
        operation: 'repository',
        resources: [
          ...directories.map((fsPath) => ({ path: fsPath, isDirectory: true })),
          ...(plan.paths ?? [])
            .filter((fsPath) => !directories.includes(fsPath))
            .map((fsPath) => ({ path: fsPath, isDirectory: false })),
        ],
        reaches: plan.reaches,
        detail: plan.detail,
        effects: plan.paths?.length ? plan.paths.map((fsPath) => `tool:${this.id}:${fsPath}`) : undefined,
      },
      context?.signal,
    );

    const currentRoot = await this.repositoryRoot(folder, context?.signal);

    if (typeof currentRoot !== 'string') {
      return currentRoot;
    }

    if (currentRoot !== repository) {
      return toolFailure('error', this.id, undefined, {
        reason: 'resource_changed',
        message: 'The Git repository changed before the command ran. Nothing was executed. Try again.',
        executed: false,
        retryable: true,
      });
    }

    // What the command reaches was listed before the dialog: it must still be what the user approved.
    if (plan.reaches) {
      const current = await this.plan(input, folder, context?.signal);

      if (
        !('args' in current) ||
        JSON.stringify([current.args, current.paths, current.reaches]) !==
          JSON.stringify([plan.args, plan.paths, plan.reaches])
      ) {
        return toolFailure('error', this.id, undefined, {
          reason: 'resource_changed',
          message: 'The files git would act on changed before the command ran. Nothing was executed. Try again.',
          executed: false,
          retryable: true,
        });
      }
    }

    await authorization.revalidate();

    return this.run(plan, folder, context?.signal);
  }

  private async repositoryRoot(folder: string, signal?: AbortSignal): Promise<string | ToolExecutionResult> {
    const run = await this.prepare(['rev-parse', '--show-toplevel'], folder, signal);
    const top = run.stdout.replace(/\r?\n$/, '');

    if (run.started && run.exitCode === 0 && !run.truncated && path.isAbsolute(top)) {
      return (await resolvePath(top)).uri.fsPath;
    }

    const reason = run.aborted
      ? 'cancelled_by_user'
      : !run.started && run.spawnError?.code === 'ENOENT'
        ? 'git_not_found'
        : /not a git repository/i.test(run.stderr)
          ? 'not_a_git_repository'
          : 'repository_detection_failed';

    return toolFailure(run.aborted ? 'cancelled' : 'error', this.id, folder, {
      reason,
      message: 'Git could not establish the repository root. No requested Git operation was executed.',
      executed: false,
      retryable: false,
      content: run.stderr || undefined,
    });
  }

  // Runs a plan without asking: for the read-only commands a tool uses to describe what it is about to do.
  protected async capture(args: string[], repository: string, signal?: AbortSignal): Promise<string | undefined> {
    const run = await this.prepare(args, repository, signal);

    return run.started && run.exitCode === 0 ? run.stdout.trim() : undefined;
  }

  protected prepare(args: string[], repository: string, signal?: AbortSignal): Promise<GitRunResult> {
    this.accessGuard.assertAvailable(this, `prepare ${this.name} in ${repository}`, signal, [
      { path: repository, isDirectory: true },
    ]);

    return runGit({
      args: ['--no-optional-locks', ...args],
      cwd: repository,
      timeoutMs: DEFAULT_TIMEOUT_MS,
      signal,
    });
  }

  private resolveRepository(folder: string | undefined): string | ToolExecutionResult {
    const roots = getWorkspaceRoots();

    if (roots.length === 0) {
      return toolFailure('error', this.id, undefined, {
        reason: 'no_workspace',
        message: 'No workspace folder is open.',
        executed: false,
        retryable: false,
      });
    }

    const filesystemRoots = roots.filter((root) => root.scheme === 'file');

    if (filesystemRoots.length === 0) {
      return toolFailure('error', this.id, undefined, {
        reason: 'git_requires_filesystem',
        message: 'Git tools require a workspace backed by a filesystem path available to the git executable.',
        executed: false,
        retryable: false,
      });
    }

    const chosen = folder ? filesystemRoots.find((root) => path.basename(root.fsPath) === folder) : filesystemRoots[0];

    return (
      chosen?.fsPath ??
      toolFailure('error', this.id, folder, {
        reason: 'unknown_folder',
        message:
          `No filesystem-backed workspace folder is named "${folder}". ` +
          `Open folders: ${filesystemRoots.map((root) => path.basename(root.fsPath)).join(', ')}.`,
        executed: false,
        retryable: true,
      })
    );
  }

  private async run(plan: GitPlan, repository: string, signal?: AbortSignal): Promise<ToolExecutionResult> {
    const timeoutMs = plan.timeoutMs ?? DEFAULT_TIMEOUT_MS;
    const run = await runGit({
      args: this.readOnlyCompatible ? ['--no-optional-locks', ...plan.args] : plan.args,
      cwd: repository,
      timeoutMs,
      signal,
    });
    const resource = `git ${plan.args[0]}`;
    const details = {
      command: plan.args[0],
      exitCode: run.exitCode,
      durationMs: run.durationMs,
      outputTruncated: run.truncated,
    };

    if (!run.started) {
      if (run.aborted) {
        return toolFailure('cancelled', this.id, resource, {
          reason: 'cancelled_by_user',
          message: 'The request was cancelled before git started. Nothing was executed.',
          executed: false,
          retryable: true,
        });
      }

      return toolFailure('error', this.id, resource, {
        reason: run.spawnError?.code === 'ENOENT' ? 'git_not_found' : 'spawn_failed',
        message:
          run.spawnError?.code === 'ENOENT'
            ? 'git is not installed or not on the PATH, so no git tool can work.'
            : `git could not be started: ${run.spawnError?.message ?? 'unknown error'}`,
        executed: false,
        retryable: false,
      });
    }

    const output = [run.stdout && run.stdout, run.stderr && `[stderr]\n${run.stderr}`].filter(Boolean).join('\n');

    if (run.aborted || run.timedOut || run.terminatedBySignal) {
      const why = run.aborted
        ? 'stopped by cancellation'
        : run.timedOut
          ? `stopped after ${timeoutMs} ms`
          : `terminated by ${run.terminatedBySignal}`;

      return toolFailure(run.aborted ? 'cancelled' : 'interrupted', this.id, resource, {
        reason: run.aborted ? 'cancelled_by_user' : run.timedOut ? 'timeout' : 'terminated_by_signal',
        message: this.readOnlyCompatible
          ? `git was ${why}.`
          : `git was ${why}. It may have partially run: check the state with git_status before anything else.`,
        executed: true,
        retryable: false,
        content: output,
        details,
      });
    }

    if (run.exitCode !== 0) {
      const notRepository = /not a git repository/i.test(run.stderr);

      return toolFailure('error', this.id, resource, {
        reason: notRepository ? 'not_a_git_repository' : 'git_failed',
        message: notRepository
          ? 'The workspace folder is not a git repository.'
          : `git exited with code ${run.exitCode}. The message is in the content.`,
        executed: !notRepository,
        retryable: false,
        content: truncateText(output).text,
        details,
      });
    }

    const text = truncateText(output);

    return toolSuccess(this.id, resource, {
      content: text.text || undefined,
      message: text.text ? undefined : 'git finished without output.',
      details: { ...details, truncatedForContext: text.truncated },
    });
  }
}
