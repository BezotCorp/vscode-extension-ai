import * as path from 'node:path';
import * as vscode from 'vscode';

import { collectRepositoryContext } from '../../../context/repository_guidance';
import { resolvePath, resourcePath } from '../../../workspace';
import type { SecurityAuthorization, SecurityService, Tool, ToolExecutionContext, ToolExecutionResult } from '../..';
import { baseEnvironment } from '../../base_environment';
import { toolFailure, toolSuccess } from '../../tool_result';
import { runProcess } from '../process/run_process_common';
import { authorizeCargoPlans } from './authorize_cargo_plans';
import { type CargoContext, resolveCargoContext } from './cargo_metadata';
import type { CodePathPlan } from './code_path_plan';
import type { NodeContext } from './node_project';
import { resolveCodePathPlan } from './resolve_code_path_plan';
import { runNodeScript } from './run_node_script_common';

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

  constructor(private readonly accessGuard: SecurityService) {}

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

    this.accessGuard.assertAvailable(this, 'inspect repository formatting', context?.signal);

    const roots = await repositoryRoots(paths);
    const repositories = await Promise.all((roots.length > 0 ? roots : [undefined]).map(collectRepositoryContext));
    const repository = repositories[0];
    const repositoryFormatting = repositories
      .flatMap((candidate) => candidate?.capabilities ?? [])
      .find((capability) => capability.kind === 'format' && capability.management === 'repository');

    // One repository's workflow says nothing about another's.
    if (repositoryFormatting && repositories.length > 1) {
      return toolFailure('error', this.id, paths.join(', '), {
        reason: 'mixed_repositories',
        message: `The paths belong to several repositories (${roots.join(', ')}) and at least one manages its own formatting. Call format_code once per repository. Nothing was executed.`,
        executed: false,
        retryable: true,
      });
    }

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

    const plans: CodePathPlan[] = [];

    for (const inputPath of paths) {
      const planned = await resolveCodePathPlan(inputPath);

      if ('status' in planned) {
        return toolFailure('error', this.id, inputPath, {
          reason: 'project_detection_failed',
          message: planned.message,
          executed: false,
          retryable: true,
        });
      }

      plans.push(planned);
    }

    const cargoAuthorization = await authorizeCargoPlans(
      this.accessGuard,
      this,
      plans,
      'determine the Rust formatting project',
      'Cargo metadata may resolve dependencies and update the lockfile. The formatter and its package scope will be authorized separately.',
      context?.signal,
    );

    const requested: RequestedPath[] = [];

    for (const plan of plans) {
      if (plan.kind === 'node') {
        requested.push(plan);
        continue;
      }

      if (!cargoAuthorization) {
        throw new Error('Missing Cargo authorization.');
      }

      await cargoAuthorization.revalidate();
      const cargo = await resolveCargoContext(plan.metadataDirectory, context?.signal);

      if (cargo.status !== 'success') {
        return toolFailure('error', this.id, plan.display, {
          reason: 'project_detection_failed',
          message:
            plan.fallbackMessage ?? (cargo.status === 'cancelled' ? 'Project detection was cancelled.' : cargo.message),
          executed: false,
          retryable: true,
        });
      }

      if (plan.packageRoot === undefined || path.relative(plan.packageRoot, cargo.context.package.root) !== '') {
        const message = `Cargo selected the package at "${cargo.context.package.root}", which is not the one that was authorized.`;

        return toolFailure('error', this.id, plan.display, {
          reason: 'project_detection_failed',
          message,
          executed: false,
          retryable: false,
        });
      }

      requested.push({
        kind: 'rust',
        display: plan.display,
        absolute: plan.absolute,
        isDirectory: plan.isDirectory,
        cargo: cargo.context,
      });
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
    const authorizations = new Map<FormatGroup, SecurityAuthorization>();

    for (const group of grouped.groups.values()) {
      const projectName = group.kind === 'rust' ? group.cargo.package.name : group.node.package.name;
      const packageRoot = group.kind === 'rust' ? group.cargo.package.root : group.node.package.root;

      const authorization = await this.accessGuard.authorize(
        {
          tool: this,
          action: `format code in ${projectName}`,
          actionLabel: `Format code in ${projectName}`,
          operation: 'project',
          resources: [
            { path: packageRoot, isDirectory: true },
            ...group.paths
              .filter((requestedPath) => requestedPath.absolute !== packageRoot)
              .map((requestedPath) => ({
                path: requestedPath.absolute,
                isDirectory: requestedPath.isDirectory,
              })),
          ],
          detail:
            group.kind === 'rust'
              ? 'The Rust project formatter will modify source files in the selected Cargo package as required by the project formatter.'
              : `The project-declared "${group.script}" formatting script will run for Node package "${projectName}" and may modify files in that package.`,
        },
        context?.signal,
      );
      authorizations.set(group, authorization);
    }

    for (const group of grouped.groups.values()) {
      const authorization = authorizations.get(group);

      if (!authorization) {
        throw new Error('Missing formatter authorization.');
      }

      await authorization.revalidate();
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
}

// The repository owning each path: the nearest directory with git metadata or declared hooks, else the window folder.
async function repositoryRoots(paths: string[]): Promise<string[]> {
  const roots = new Set<string>();

  for (const inputPath of paths) {
    let resolved: Awaited<ReturnType<typeof resolvePath>>;

    try {
      resolved = await resolvePath(inputPath);
    } catch {
      continue;
    }

    if (resolved.uri.scheme !== 'file') {
      continue;
    }

    let found: string | undefined;

    for (let current = resolved.uri.fsPath; found === undefined; current = path.dirname(current)) {
      if ((await exists(path.join(current, '.git'))) || (await exists(path.join(current, '.githooks')))) {
        found = current;
      }

      if (path.dirname(current) === current) {
        break;
      }
    }

    const owner = found ?? resolved.currentWindowRoot?.fsPath;

    if (owner !== undefined) {
      roots.add(owner);
    }
  }

  return [...roots];
}

async function exists(fsPath: string): Promise<boolean> {
  try {
    await vscode.workspace.fs.stat(vscode.Uri.file(fsPath));
    return true;
  } catch {
    return false;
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
  return runNodeScript(context, script, FORMAT_TIMEOUT_MS, signal);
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

  return (
    relative === '' || (!(relative === '..' || relative.startsWith(`..${path.sep}`)) && !path.isAbsolute(relative))
  );
}

function displayExecutionScope(packageRoot: string, workspaceRoot: string): string {
  if (containsPath(workspaceRoot, packageRoot)) {
    const relative = path.relative(workspaceRoot, packageRoot);

    return (relative || '.').split(path.sep).join('/');
  }

  return path.normalize(packageRoot).split(path.sep).join('/');
}
