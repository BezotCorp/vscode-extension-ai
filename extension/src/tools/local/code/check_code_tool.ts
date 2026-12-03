import * as path from 'node:path';
import * as vscode from 'vscode';

import { resolvePath, resourcePath } from '../../../workspace';
import type { Tool, ToolAccessGuard, ToolExecutionContext, ToolExecutionResult } from '../..';
import { toolFailure, toolSuccess } from '../../tool_result';
import { parseCargoOutput } from './cargo_message';
import { type CargoContext, type CargoMetadataResult, type CargoPackage, resolveCargoContext } from './cargo_metadata';
import type { CodeCheckResult, CodeDiagnostic } from './check_code_types';
import { runCargoCheck } from './run_cargo_check';

type RequestedPath = {
  display: string;
  absolute: string;
  isDirectory: boolean;
  cargo: CargoContext;
};

type CargoMetadataFailure = Exclude<CargoMetadataResult, { status: 'success' }>;

type CargoGroup = {
  cargo: CargoContext;
  paths: RequestedPath[];
};

export class CheckCodeTool implements Tool {
  readonly id = 'check_code';
  readonly name = 'Check Code';
  readonly permissionDefault = 'ask' as const;

  // Validation invokes project tooling. Cargo may execute build scripts, proc macros,
  // compiler wrappers and other project-controlled programs.
  readonly requiresTrust = true;

  // Although validation does not intentionally edit source code, project-controlled
  // tooling can create artifacts or perform arbitrary side effects. It therefore
  // cannot be guaranteed safe in read-only mode.
  readonly readOnlyCompatible = false;

  readonly description =
    'Checks whether code is valid in its real project context. Pass exactly the files or directories you want checked. The tool may validate a broader technical scope when the language requires it, but reports results for the requested scope. If another part of the project or a local dependency prevents the requested code from being verified, the result is indeterminate and suggests a useful broader scope. Currently supports Rust projects.';

  readonly parameters = {
    type: 'object' as const,
    properties: {
      paths: {
        type: 'array',
        description:
          'Files or directories to check. Use the narrowest scope that answers your question; pass multiple paths when you want all of them checked.',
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

    const requested: RequestedPath[] = [];

    for (const inputPath of paths) {
      const resolved = await this.resolveRequestedPath(inputPath, context?.signal);

      if ('status' in resolved) {
        return metadataFailure(this.id, inputPath, resolved);
      }

      requested.push(resolved);
    }

    const groups = groupByPackage(requested);

    for (const group of groups.values()) {
      await this.accessGuard.authorize(
        {
          tool: this,
          action: `check code in ${group.cargo.package.name}`,
          actionLabel: `Check code in ${group.cargo.package.name}`,
          resources: group.paths.map((requestedPath) => ({
            path: requestedPath.absolute,
            isDirectory: requestedPath.isDirectory,
            boundary: {
              kind: 'currentWindow' as const,
              root: group.cargo.workspaceRoot,
            },
          })),
          detail:
            'Project validation can execute code controlled by the project, including Rust build scripts, procedural macros and compiler wrappers.',
        },
        context?.signal,
      );
    }

    const results: CodeCheckResult[] = [];

    for (const group of groups.values()) {
      const run = await runCargoCheck(
        group.cargo.package.manifestPath,
        group.cargo.package.name,
        group.cargo.workspaceRoot,
        context?.signal,
      );

      if (!run.started) {
        if (run.aborted) {
          return toolFailure('cancelled', this.id, undefined, {
            reason: 'cancelled_by_user',
            message: 'The code check was cancelled before project validation started.',
            executed: false,
            retryable: true,
          });
        }

        return toolFailure('error', this.id, group.cargo.package.root, {
          reason: run.spawnError?.code === 'ENOENT' ? 'validator_not_found' : 'spawn_failed',
          message:
            run.spawnError?.code === 'ENOENT'
              ? 'The Rust validation backend is unavailable because cargo is not installed or not on PATH.'
              : `The Rust validation backend could not start: ${run.spawnError?.message ?? 'unknown error'}`,
          executed: false,
          retryable: false,
        });
      }

      if (run.aborted || run.timedOut || run.terminatedBySignal) {
        return toolFailure(run.aborted ? 'cancelled' : 'interrupted', this.id, group.cargo.package.root, {
          reason: run.aborted ? 'cancelled_by_user' : run.timedOut ? 'timeout' : 'terminated_by_signal',
          message: run.aborted
            ? 'The code check was cancelled.'
            : run.timedOut
              ? 'The code check timed out before validity could be established.'
              : `The code check was terminated by ${run.terminatedBySignal}.`,
          executed: true,
          retryable: !run.aborted,
        });
      }

      const parsed = parseCargoOutput(
        run.stdout,
        group.cargo.localPackages,
        group.cargo.package.root,
        group.cargo.workspaceRoot,
      );

      for (const requestedPath of group.paths) {
        results.push(
          classifyRequestedPath(
            requestedPath,
            parsed.diagnostics,
            parsed.buildFinished,
            parsed.buildSucceeded,
            run.exitCode,
          ),
        );
      }
    }

    const invalid = results.filter((result) => result.status === 'invalid').length;
    const indeterminate = results.filter((result) => result.status === 'indeterminate').length;
    const valid = results.length - invalid - indeterminate;

    return toolSuccess(this.id, paths.join(', '), {
      content: formatResults(results),
      details: {
        valid,
        invalid,
        indeterminate,
        requested: results.length,
        results,
      },
    });
  }

  private async resolveRequestedPath(
    inputPath: string,
    signal?: AbortSignal,
  ): Promise<RequestedPath | CargoMetadataFailure> {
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

    if (isFile && path.extname(resolved.uri.fsPath).toLowerCase() !== '.rs') {
      return {
        status: 'failed',
        message: `"${inputPath}" is not supported yet. check_code currently supports Rust source files and Rust project directories.`,
      };
    }

    const metadataCwd = isDirectory ? resolved.uri.fsPath : path.dirname(resolved.uri.fsPath);
    const cargo = await resolveCargoContext(metadataCwd, signal);

    if (cargo.status !== 'success') {
      return cargo;
    }

    if (!containsPath(cargo.context.package.root, resolved.uri.fsPath)) {
      return {
        status: 'failed',
        message: `Cargo found package "${cargo.context.package.name}", but it does not contain "${inputPath}".`,
      };
    }

    return {
      display: resourcePath(resolved.uri),
      absolute: path.normalize(resolved.uri.fsPath),
      isDirectory,
      cargo: cargo.context,
    };
  }
}

function metadataFailure(operation: string, resource: string, result: CargoMetadataFailure): ToolExecutionResult {
  if (result.status === 'cancelled') {
    return toolFailure('cancelled', operation, resource, {
      reason: 'cancelled_by_user',
      message: 'The code check was cancelled while determining the project context.',
      executed: false,
      retryable: true,
    });
  }

  if (result.status === 'unavailable') {
    return toolFailure('error', operation, resource, {
      reason: 'validator_not_found',
      message: result.message,
      executed: false,
      retryable: false,
    });
  }

  return toolFailure('error', operation, resource, {
    reason: 'project_detection_failed',
    message: result.message,
    executed: false,
    retryable: true,
  });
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

function groupByPackage(requested: RequestedPath[]): Map<string, CargoGroup> {
  const groups = new Map<string, CargoGroup>();

  for (const requestedPath of requested) {
    const key = requestedPath.cargo.package.id;
    const existing = groups.get(key);

    if (existing) {
      existing.paths.push(requestedPath);
    } else {
      groups.set(key, {
        cargo: requestedPath.cargo,
        paths: [requestedPath],
      });
    }
  }

  return groups;
}

function classifyRequestedPath(
  requested: RequestedPath,
  diagnostics: CodeDiagnostic[],
  buildFinished: boolean,
  buildSucceeded: boolean | undefined,
  exitCode: number | null,
): CodeCheckResult {
  const relevant = diagnostics.filter((diagnostic) =>
    requested.isDirectory
      ? containsPath(requested.absolute, diagnostic.path)
      : samePath(requested.absolute, diagnostic.path),
  );

  const errors = relevant.filter((diagnostic) => isError(diagnostic.severity));

  if (errors.length > 0) {
    return {
      path: requested.display,
      status: 'invalid',
      diagnostics: relevant,
      message: `${errors.length} error diagnostic(s) apply to the requested scope.`,
    };
  }

  if (buildFinished && buildSucceeded === true && exitCode === 0) {
    return {
      path: requested.display,
      status: 'valid',
      diagnostics: relevant,
      message: 'The requested scope is valid in its project context.',
    };
  }

  const blocking = diagnostics.filter((diagnostic) => isError(diagnostic.severity));
  const blockingPackages = findBlockingPackages(requested.cargo.localPackages, blocking);
  const suggestedScope = chooseSuggestedScope(requested, blocking, blockingPackages);

  return {
    path: requested.display,
    status: 'indeterminate',
    diagnostics: relevant,
    message: indeterminateMessage(blocking, blockingPackages),
    ...(suggestedScope ? { suggestedScope } : {}),
  };
}

function findBlockingPackages(localPackages: CargoPackage[], diagnostics: CodeDiagnostic[]): CargoPackage[] {
  const packages = new Map<string, CargoPackage>();

  for (const diagnostic of diagnostics) {
    const cargoPackage = localPackages
      .filter((candidate) => containsPath(candidate.root, diagnostic.path))
      .sort((left, right) => right.root.length - left.root.length)[0];

    if (cargoPackage) {
      packages.set(cargoPackage.id, cargoPackage);
    }
  }

  return [...packages.values()];
}

function indeterminateMessage(diagnostics: CodeDiagnostic[], blockingPackages: CargoPackage[]): string {
  if (diagnostics.length === 0) {
    return 'Project validation did not complete successfully, so the requested scope cannot be declared valid.';
  }

  if (blockingPackages.length === 1) {
    return `The requested scope has no reported error, but validation is blocked by ${diagnostics.length} error diagnostic(s) in local package "${blockingPackages[0].name}".`;
  }

  if (blockingPackages.length > 1) {
    return `The requested scope has no reported error, but validation is blocked by ${diagnostics.length} error diagnostic(s) across ${blockingPackages.length} local packages.`;
  }

  return `The requested scope has no reported error, but validation is blocked by ${diagnostics.length} error diagnostic(s) outside that scope.`;
}

function chooseSuggestedScope(
  requested: RequestedPath,
  diagnostics: CodeDiagnostic[],
  blockingPackages: CargoPackage[],
): string {
  const blockingPaths = [...new Set(diagnostics.map((diagnostic) => diagnostic.path))];

  if (blockingPaths.length === 1) {
    return displaySuggestedPath(blockingPaths[0], requested);
  }

  if (blockingPackages.length === 1) {
    return displaySuggestedPath(blockingPackages[0].root, requested);
  }

  if (blockingPackages.length > 1) {
    const workspaceBlockingPackages = blockingPackages.filter((cargoPackage) => cargoPackage.workspaceMember);

    if (workspaceBlockingPackages.length === blockingPackages.length) {
      return displaySuggestedPath(requested.cargo.workspaceRoot, requested);
    }

    return displaySuggestedPath(requested.cargo.package.root, requested);
  }

  if (!samePath(requested.absolute, requested.cargo.package.root)) {
    return displaySuggestedPath(requested.cargo.package.root, requested);
  }

  return displaySuggestedPath(requested.cargo.workspaceRoot, requested);
}

function formatResults(results: CodeCheckResult[]): string {
  return results
    .map((result) => {
      const lines = [`${result.path}: ${result.status}`, result.message];

      for (const diagnostic of result.diagnostics) {
        const location =
          diagnostic.line === undefined
            ? diagnostic.path
            : `${diagnostic.path}:${diagnostic.line}${diagnostic.column === undefined ? '' : `:${diagnostic.column}`}`;

        lines.push(
          `${diagnostic.severity}: ${location}: ${diagnostic.code ? `[${diagnostic.code}] ` : ''}${diagnostic.message}`,
        );
      }

      if (result.suggestedScope) {
        lines.push(
          `Suggested next scope: ${result.suggestedScope}. Reuse check_code with this scope if you need the blocking diagnostics.`,
        );
      }

      return lines.filter(Boolean).join('\n');
    })
    .join('\n\n');
}

function isError(severity: string): boolean {
  return severity === 'error' || severity === 'failure-note';
}

function samePath(left: string, right: string): boolean {
  return path.normalize(left) === path.normalize(right);
}

function containsPath(parent: string, child: string): boolean {
  const relative = path.relative(path.normalize(parent), path.normalize(child));

  return relative === '' || (!relative.startsWith('..') && !path.isAbsolute(relative));
}

function displaySuggestedPath(value: string, requested: RequestedPath): string {
  if (containsPath(requested.cargo.workspaceRoot, value)) {
    const relative = path.relative(requested.cargo.workspaceRoot, value);

    return (relative || '.').split(path.sep).join('/');
  }

  return path.normalize(value).split(path.sep).join('/');
}
