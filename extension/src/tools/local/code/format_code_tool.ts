import * as path from 'node:path';
import * as vscode from 'vscode';

import { collectRepositoryContext } from '../../../context/repository_guidance';
import { resolvePath, resourcePath } from '../../../workspace';
import type { Tool, ToolAccessGuard, ToolExecutionContext, ToolExecutionResult } from '../..';
import { baseEnvironment } from '../../base_environment';
import { toolFailure, toolSuccess } from '../../tool_result';
import { runProcess } from '../process/run_process';
import { type CargoContext, resolveCargoContext } from './cargo_metadata';
import { isNodeSourcePath, type NodeContext, resolveNodeContext } from './node_project';

const FORMAT_TIMEOUT_MS = 120_000;
const NODE_FORMAT_SCRIPT_NAMES = ['format', 'fmt'] as const;

type RustRequestedPath = {
  kind: 'rust';
  display: string;
  absolute: string;
  isDirectory: boolean;
  cargo: CargoContext;
};

type NodeRequestedPath = {
  kind: 'node';
  display: string;
  absolute: string;
  isDirectory: boolean;
  node: NodeContext;
};

type RequestedPath = RustRequestedPath | NodeRequestedPath;

type RustGroup = {
  kind: 'rust';
  cargo: CargoContext;
  paths: RustRequestedPath[];
};

type NodeGroup = {
  kind: 'node';
  node: NodeContext;
  script: string;
  paths: NodeRequestedPath[];
};

type FormatGroup = RustGroup | NodeGroup;

type ResolutionFailure = {
  status: 'failed';
  message: string;
};

export class FormatCodeTool implements Tool {
  readonly id = 'format_code';
  readonly name = 'Format Code';
  readonly permissionDefault = 'ask' as const;
  readonly requiresTrust = true;
  readonly readOnlyCompatible = false;
  readonly editsFiles = true;

  readonly description =
    'Formats requested code according to the repository workflow. Pass exactly the files or directories whose formatting you want handled. If repository hooks own formatting, the tool does not duplicate or force that work: active hooks defer formatting to their normal trigger, while inactive hooks are reported so they can be activated. Otherwise the backend selects a reliable project formatter without exposing formatter or package-manager commands.';

  readonly parameters = {
    type: 'object' as const,
    properties: {
      paths: {
        type: 'array',
        description:
          'Files or directories whose formatting should be handled. The backend decides how the repository implements that intention.',
        items: {
          type: 'string',
        },
      },
    },
    required: ['paths'],
  };

  constructor(private readonly accessGuard: ToolAccessGuard) {}

  async execute(input: unknown, context?: ToolExecutionContext): Promise<ToolExecutionResult> {
    const paths = readPaths(input);

    if (!paths) {
      return toolFailure('error', this.id, undefined, {
        reason: 'invalid_arguments',
        message: 'Argument "paths" must be a non-empty array of file or directory paths.',
        executed: false,
        retryable: true,
      });
    }

    const repository = await collectRepositoryContext();
    const repositoryFormatting = repository?.capabilities?.find(
      (capability) => capability.kind === 'format' && capability.management === 'repository',
    );

    if (repositoryFormatting?.automation) {
      const requested = await resolveRequestedResources(paths);

      if ('failure' in requested) {
        return toolFailure('error', this.id, requested.resource, {
          reason: 'invalid_path',
          message: requested.failure,
          executed: false,
          retryable: true,
        });
      }

      if (repositoryFormatting.automation.active) {
        return {
          status: 'success',
          operation: this.id,
          resource: requested.resources.map((resource) => resource.display).join(', '),
          executed: false,
          retryable: false,
          message:
            `Formatting is repository-managed by the active ${repositoryFormatting.automation.trigger} hook. ` +
            'Do not force or duplicate that formatting now. It will run through the repository workflow when that hook is naturally triggered; this does not mean a commit should be created just to trigger it.',
          details: {
            status: 'deferred_to_hook',
            requestedPaths: requested.resources.map((resource) => resource.display),
            trigger: repositoryFormatting.automation.trigger,
            hooksActive: true,
          },
        };
      }

      return {
        status: 'success',
        operation: this.id,
        resource: requested.resources.map((resource) => resource.display).join(', '),
        executed: false,
        retryable: true,
        message: repository?.hooks?.installationAvailable
          ? `Formatting is repository-managed by the ${repositoryFormatting.automation.trigger} hook, but repository hooks are inactive. Do not bypass the repository workflow with a native formatter. Use install_repository_hooks to request activation before relying on this formatting automation.`
          : `Formatting is repository-managed by the ${repositoryFormatting.automation.trigger} hook, but repository hooks are inactive and no repository-provided hook installer is available. Do not bypass the repository workflow with a native formatter.`,
        details: {
          status: 'repository_hooks_inactive',
          requestedPaths: requested.resources.map((resource) => resource.display),
          trigger: repositoryFormatting.automation.trigger,
          hooksActive: false,
          installationAvailable: repository?.hooks?.installationAvailable ?? false,
        },
      };
    }

    const requested: RequestedPath[] = [];

    for (const inputPath of paths) {
      const resolved = await this.resolveRequestedPath(inputPath, context?.signal);

      if ('status' in resolved) {
        return toolFailure('error', this.id, inputPath, {
          reason: 'project_detection_failed',
          message: resolved.message,
          executed: false,
          retryable: true,
        });
      }

      requested.push(resolved);
    }

    const grouped = groupRequestedPaths(requested);

    if ('failure' in grouped) {
      return toolFailure('error', this.id, grouped.resource, {
        reason: 'formatter_not_found',
        message: grouped.failure,
        executed: false,
        retryable: false,
      });
    }

    const results: Array<Record<string, unknown>> = [];

    for (const group of grouped.groups.values()) {
      const boundaryRoot = group.kind === 'rust' ? group.cargo.workspaceRoot : group.node.workspaceRoot;
      const projectName = group.kind === 'rust' ? group.cargo.package.name : group.node.package.name;

      await this.accessGuard.authorize(
        {
          tool: this,
          action: `format code in ${projectName}`,
          actionLabel: `Format code in ${projectName}`,
          resources: group.paths.map((requestedPath) => ({
            path: requestedPath.absolute,
            isDirectory: requestedPath.isDirectory,
            boundary: {
              kind: 'currentWindow' as const,
              root: boundaryRoot,
            },
          })),
          detail:
            group.kind === 'rust'
              ? 'The Rust project formatter will modify source files in the selected Cargo package as required by the project formatter.'
              : `The project-declared "${group.script}" formatting script will run for Node package "${projectName}" and may modify files in that package.`,
        },
        context?.signal,
      );

      const run =
        group.kind === 'rust'
          ? runRustFormatter(group.cargo, context?.signal)
          : runNodeFormatter(group.node, group.script, context?.signal);

      const completed = await run;
      const resource = group.paths.map((candidate) => candidate.display).join(', ');
      const failure = processFailure(this.id, resource, group.kind, completed);

      if (failure) {
        return failure;
      }

      if (completed.exitCode !== 0) {
        return toolFailure('error', this.id, resource, {
          reason: 'format_failed',
          message:
            group.kind === 'rust'
              ? `Rust formatting failed for Cargo package "${group.cargo.package.name}".`
              : `The project-declared "${group.script}" formatting script failed for Node package "${group.node.package.name}".`,
          executed: true,
          retryable: true,
          content: processOutput(completed.stdout, completed.stderr),
        });
      }

      results.push({
        status: 'formatted',
        requestedPaths: group.paths.map((candidate) => candidate.display),
        backend: group.kind === 'rust' ? 'rust-project-formatter' : 'node-project-formatter',
        executionScope:
          group.kind === 'rust'
            ? displayExecutionScope(group.cargo.package.root, group.cargo.workspaceRoot)
            : displayExecutionScope(group.node.package.root, group.node.workspaceRoot),
      });
    }

    return toolSuccess(this.id, paths.join(', '), {
      message: `Formatting completed for ${results.length} project scope(s).`,
      details: { results },
    });
  }

  private async resolveRequestedPath(
    inputPath: string,
    signal?: AbortSignal,
  ): Promise<RequestedPath | ResolutionFailure> {
    let resolved: Awaited<ReturnType<typeof resolvePath>>;

    try {
      resolved = await resolvePath(inputPath);
    } catch (error) {
      return {
        status: 'failed',
        message: error instanceof Error ? error.message : String(error),
      };
    }

    if (resolved.uri.scheme !== 'file') {
      return {
        status: 'failed',
        message: `"${inputPath}" is not backed by a local filesystem path.`,
      };
    }

    let stat: vscode.FileStat;

    try {
      stat = await vscode.workspace.fs.stat(resolved.uri);
    } catch {
      return {
        status: 'failed',
        message: `"${inputPath}" does not exist or cannot be inspected.`,
      };
    }

    const isDirectory = Boolean(stat.type & vscode.FileType.Directory);
    const isFile = Boolean(stat.type & vscode.FileType.File);

    if (!isDirectory && !isFile) {
      return {
        status: 'failed',
        message: `"${inputPath}" is neither a file nor a directory.`,
      };
    }

    const absolute = path.normalize(resolved.uri.fsPath);
    const display = resourcePath(resolved.uri);

    if (isFile && path.extname(absolute).toLowerCase() === '.rs') {
      const cargo = await resolveCargoContext(path.dirname(absolute), signal);

      if (cargo.status !== 'success') {
        return {
          status: 'failed',
          message: cargo.status === 'cancelled' ? 'Project detection was cancelled.' : cargo.message,
        };
      }

      return {
        kind: 'rust',
        display,
        absolute,
        isDirectory,
        cargo: cargo.context,
      };
    }

    if (isFile && !isNodeSourcePath(absolute)) {
      return {
        status: 'failed',
        message: `"${inputPath}" is not a supported Rust or Node source file.`,
      };
    }

    const workspaceRoot = resolved.currentWindowRoot?.fsPath;

    if (!workspaceRoot) {
      return {
        status: 'failed',
        message: `"${inputPath}" is outside the current workspace, so its project boundary cannot be established safely.`,
      };
    }

    const node = await resolveNodeContext(absolute, workspaceRoot);

    if (node.status === 'success') {
      return {
        kind: 'node',
        display,
        absolute,
        isDirectory,
        node: node.context,
      };
    }

    if (isDirectory) {
      const cargo = await resolveCargoContext(absolute, signal);

      if (cargo.status === 'success') {
        return {
          kind: 'rust',
          display,
          absolute,
          isDirectory,
          cargo: cargo.context,
        };
      }
    }

    return {
      status: 'failed',
      message: node.message,
    };
  }
}

async function resolveRequestedResources(paths: string[]): Promise<
  | {
      resources: Array<{
        display: string;
      }>;
    }
  | {
      failure: string;
      resource: string;
    }
> {
  const resources: Array<{ display: string }> = [];

  for (const inputPath of paths) {
    try {
      const resolved = await resolvePath(inputPath);

      if (resolved.uri.scheme !== 'file') {
        return {
          failure: `"${inputPath}" is not backed by a local filesystem path.`,
          resource: inputPath,
        };
      }

      await vscode.workspace.fs.stat(resolved.uri);

      resources.push({
        display: resourcePath(resolved.uri),
      });
    } catch {
      return {
        failure: `"${inputPath}" does not exist or cannot be inspected.`,
        resource: inputPath,
      };
    }
  }

  return { resources };
}

function groupRequestedPaths(requested: RequestedPath[]):
  | { groups: Map<string, FormatGroup> }
  | {
      failure: string;
      resource: string;
    } {
  const groups = new Map<string, FormatGroup>();

  for (const requestedPath of requested) {
    if (requestedPath.kind === 'rust') {
      const key = `rust:${requestedPath.cargo.package.id}`;
      const existing = groups.get(key);

      if (existing?.kind === 'rust') {
        existing.paths.push(requestedPath);
      } else {
        groups.set(key, {
          kind: 'rust',
          cargo: requestedPath.cargo,
          paths: [requestedPath],
        });
      }

      continue;
    }

    const script = nodeFormatScript(requestedPath.node);

    if (!script) {
      return {
        resource: requestedPath.display,
        failure:
          `Node package "${requestedPath.node.package.name}" does not declare a supported formatting script ` +
          '("format" or "fmt"), so format_code has no reliable project formatter to execute.',
      };
    }

    const key = `node:${requestedPath.node.package.root}:${script}`;
    const existing = groups.get(key);

    if (existing?.kind === 'node') {
      existing.paths.push(requestedPath);
    } else {
      groups.set(key, {
        kind: 'node',
        node: requestedPath.node,
        script,
        paths: [requestedPath],
      });
    }
  }

  return { groups };
}

function nodeFormatScript(context: NodeContext): string | undefined {
  for (const name of NODE_FORMAT_SCRIPT_NAMES) {
    if (context.package.scripts[name]) {
      return name;
    }
  }

  return undefined;
}

function runRustFormatter(context: CargoContext, signal?: AbortSignal) {
  return runProcess({
    executable: 'cargo',
    args: ['fmt', '--manifest-path', context.package.manifestPath, '--package', context.package.name],
    cwd: context.workspaceRoot,
    timeoutMs: FORMAT_TIMEOUT_MS,
    signal,
    env: baseEnvironment(['CARGO_HOME', 'RUSTUP_HOME']),
  });
}

function runNodeFormatter(context: NodeContext, script: string, signal?: AbortSignal) {
  const args =
    context.packageManager === 'pnpm'
      ? ['--dir', context.package.root, 'run', script]
      : ['--prefix', context.package.root, 'run', script];

  return runProcess({
    executable: context.packageManager,
    args,
    cwd: context.package.root,
    timeoutMs: FORMAT_TIMEOUT_MS,
    signal,
    env: baseEnvironment(['COREPACK_HOME', 'NPM_CONFIG_CACHE', 'PNPM_HOME', 'XDG_CACHE_HOME']),
  });
}

function processFailure(
  operation: string,
  resource: string,
  backend: 'rust' | 'node',
  run: Awaited<ReturnType<typeof runProcess>>,
): ToolExecutionResult | undefined {
  if (!run.started) {
    if (run.aborted) {
      return toolFailure('cancelled', operation, resource, {
        reason: 'cancelled_by_user',
        message: 'Formatting was cancelled before the formatter started.',
        executed: false,
        retryable: true,
      });
    }

    return toolFailure('error', operation, resource, {
      reason: run.spawnError?.code === 'ENOENT' ? 'formatter_not_found' : 'spawn_failed',
      message:
        run.spawnError?.code === 'ENOENT'
          ? backend === 'rust'
            ? 'The Rust formatting backend is unavailable because cargo is not installed or not on PATH.'
            : 'The Node package manager required by the project is not installed or not on PATH.'
          : `The formatter could not start: ${run.spawnError?.message ?? 'unknown error'}`,
      executed: false,
      retryable: false,
    });
  }

  if (run.aborted || run.timedOut || run.terminatedBySignal) {
    return toolFailure(run.aborted ? 'cancelled' : 'interrupted', operation, resource, {
      reason: run.aborted ? 'cancelled_by_user' : run.timedOut ? 'timeout' : 'terminated_by_signal',
      message: run.aborted
        ? 'Formatting was cancelled.'
        : run.timedOut
          ? 'Formatting timed out before completion.'
          : `Formatting was terminated by ${run.terminatedBySignal}.`,
      executed: true,
      retryable: !run.aborted,
    });
  }

  return undefined;
}

function processOutput(stdout: string, stderr: string): string | undefined {
  const output = [stdout.trim(), stderr.trim() ? `[stderr]\n${stderr.trim()}` : ''].filter(Boolean).join('\n');

  return output || undefined;
}

function readPaths(input: unknown): string[] | undefined {
  if (typeof input !== 'object' || input === null) {
    return undefined;
  }

  const value = (input as { paths?: unknown }).paths;

  if (
    !Array.isArray(value) ||
    value.length === 0 ||
    value.some((entry) => typeof entry !== 'string' || entry.trim().length === 0)
  ) {
    return undefined;
  }

  return [...new Set(value.map((entry) => entry.trim()))];
}

function containsPath(parent: string, child: string): boolean {
  const relative = path.relative(path.normalize(parent), path.normalize(child));

  return relative === '' || (!relative.startsWith('..') && !path.isAbsolute(relative));
}

function displayExecutionScope(packageRoot: string, workspaceRoot: string): string {
  if (containsPath(workspaceRoot, packageRoot)) {
    const relative = path.relative(workspaceRoot, packageRoot);

    return (relative || '.').split(path.sep).join('/');
  }

  return path.normalize(packageRoot).split(path.sep).join('/');
}
