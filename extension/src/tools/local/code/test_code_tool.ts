import * as path from 'node:path';
import * as vscode from 'vscode';

import { resolvePath, resourcePath } from '../../../workspace';
import type { Tool, ToolAccessGuard, ToolExecutionContext, ToolExecutionResult } from '../..';
import { toolFailure, toolSuccess } from '../../tool_result';
import { parseCargoOutput } from './cargo_message';
import { type CargoContext, type CargoMetadataResult, resolveCargoContext } from './cargo_metadata';
import { isNodeSourcePath, type NodeContext, nodeTestScript, resolveNodeContext } from './node_project';
import { runCargoTest } from './run_cargo_test';
import { runNodeTest } from './run_node_script_common';
import type { CodeTestResult, FailedCodeTest } from './test_code_types';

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

type CargoMetadataFailure = Exclude<CargoMetadataResult, { status: 'success' }>;

type ResolutionFailure =
  | CargoMetadataFailure
  | {
      status: 'failed';
      message: string;
    };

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

type CodeGroup = RustGroup | NodeGroup;

export class TestCodeTool implements Tool {
  readonly id = 'test_code';
  readonly name = 'Test Code';
  readonly permissionDefault = 'ask' as const;

  // Tests execute project-controlled code directly, in addition to build scripts,
  // procedural macros, compiler wrappers and other tooling used while compiling.
  readonly requiresTrust = true;

  // Tests and their build process can create files or perform arbitrary side effects.
  readonly readOnlyCompatible = false;

  readonly description =
    'Runs tests relevant to requested code in its real project context. The backend detects Rust and Node projects, including npm and pnpm packages, and executes the smallest reliable declared test scope. Rust and generic Node scripts cannot reliably map source files to individual tests, so the containing package scope is reported explicitly.';

  readonly parameters = {
    type: 'object' as const,
    properties: {
      paths: {
        type: 'array',
        description:
          'Files or directories whose behavior you want tested. Use the narrowest scope that represents your intent; the tool reports when the project requires a broader execution scope.',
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

    const grouped = groupRequestedPaths(requested);

    if ('status' in grouped) {
      return toolFailure('error', this.id, grouped.resource, {
        reason: 'project_detection_failed',
        message: grouped.message,
        executed: false,
        retryable: true,
      });
    }

    const groups = grouped.groups;

    for (const group of groups.values()) {
      const projectName = group.kind === 'rust' ? group.cargo.package.name : group.node.package.name;
      const boundaryRoot = group.kind === 'rust' ? group.cargo.workspaceRoot : group.node.workspaceRoot;

      await this.accessGuard.authorize(
        {
          tool: this,
          action: `test code in ${projectName}`,
          actionLabel: `Test code in ${projectName}`,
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
              ? 'Project tests execute code controlled by the project and may also run Rust build scripts, procedural macros and compiler wrappers.'
              : `Project tests execute the package-declared "${group.script}" script through ${group.node.packageManager}.`,
        },
        context?.signal,
      );
    }

    const results: CodeTestResult[] = [];

    for (const group of groups.values()) {
      if (group.kind === 'rust') {
        const run = await runCargoTest(
          group.cargo.package.manifestPath,
          group.cargo.package.name,
          group.cargo.workspaceRoot,
          context?.signal,
        );

        const failure = testProcessFailure(this.id, group.cargo.package.root, 'Rust test backend', 'cargo', run);

        if (failure) {
          return failure;
        }

        const parsed = parseCargoOutput(
          run.stdout,
          group.cargo.localPackages,
          group.cargo.package.root,
          group.cargo.workspaceRoot,
        );
        const failedTests = parseFailedTests(`${run.stdout}\n${run.stderr}`);
        const diagnostics = parsed.diagnostics.filter((diagnostic) => isError(diagnostic.severity));
        const requestedPaths = group.paths.map((requestedPath) => requestedPath.display);
        const executionScope = displayExecutionScope(group.cargo.package.root, group.cargo.workspaceRoot);

        if (run.exitCode === 0) {
          results.push({
            requestedPaths,
            executionScope,
            status: 'passed',
            failedTests: [],
            diagnostics: [],
            message:
              requestedPaths.length === 1
                ? `The containing Cargo package passed its tests. Rust does not provide a reliable source-file-to-test mapping, so package "${group.cargo.package.name}" was tested.`
                : `The containing Cargo package passed its tests for all requested paths. Package "${group.cargo.package.name}" was the smallest reliable Rust test scope.`,
          });
        } else {
          results.push({
            requestedPaths,
            executionScope,
            status: 'failed',
            failedTests,
            diagnostics,
            message: failureMessage(group.cargo.package.name, failedTests, diagnostics),
          });
        }

        continue;
      }

      const run = await runNodeTest(group.node, group.script, context?.signal);
      const failure = testProcessFailure(
        this.id,
        group.node.package.root,
        'Node test backend',
        group.node.packageManager,
        run,
      );

      if (failure) {
        return failure;
      }

      const requestedPaths = group.paths.map((requestedPath) => requestedPath.display);
      const executionScope = displayExecutionScope(group.node.package.root, group.node.workspaceRoot);

      const nodeFailureOutput =
        run.exitCode === 0 ? undefined : boundedNodeFailureOutput(`${run.stdout}\n${run.stderr}`);

      results.push({
        requestedPaths,
        executionScope,
        status: run.exitCode === 0 ? 'passed' : 'failed',
        failedTests:
          nodeFailureOutput === undefined
            ? []
            : [
                {
                  name: `${group.script} script`,
                  output: nodeFailureOutput,
                },
              ],
        diagnostics: [],
        message:
          run.exitCode === 0
            ? `Node package "${group.node.package.name}" passed its declared "${group.script}" test script. Package scope was used because generic Node scripts do not provide a reliable source-file-to-test mapping.`
            : `Node package "${group.node.package.name}" failed its declared "${group.script}" test script. The failure belongs to the package test scope and is not falsely attributed to an individual requested source file.`,
      });
    }

    const failed = results.filter((result) => result.status === 'failed').length;
    const passed = results.length - failed;

    return toolSuccess(this.id, paths.join(', '), {
      content: formatResults(results),
      details: {
        passed,
        failed,
        requested: paths.length,
        executionScopes: results.length,
        results,
      },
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
        return cargo;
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
        message: `"${inputPath}" is outside the current workspace, so its Node project boundary cannot be established safely.`,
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

    return node;
  }
}

function metadataFailure(operation: string, resource: string, result: CargoMetadataFailure): ToolExecutionResult {
  if (result.status === 'cancelled') {
    return toolFailure('cancelled', operation, resource, {
      reason: 'cancelled_by_user',
      message: 'The code test was cancelled while determining the project context.',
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

function groupRequestedPaths(
  requested: RequestedPath[],
): { groups: Map<string, CodeGroup> } | { status: 'failed'; resource: string; message: string } {
  const groups = new Map<string, CodeGroup>();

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

    const script = nodeTestScript(requestedPath.node);

    if (!script) {
      return {
        status: 'failed',
        resource: requestedPath.display,
        message: `Node package "${requestedPath.node.package.name}" does not declare a "test" script, so test_code has no project-declared test capability to execute.`,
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

function testProcessFailure(
  operation: string,
  resource: string,
  backend: string,
  executable: string,
  run: Awaited<ReturnType<typeof runCargoTest>>,
): ToolExecutionResult | undefined {
  if (!run.started) {
    if (run.aborted) {
      return toolFailure('cancelled', operation, resource, {
        reason: 'cancelled_by_user',
        message: 'The code test was cancelled before project tests started.',
        executed: false,
        retryable: true,
      });
    }

    return toolFailure('error', operation, resource, {
      reason: run.spawnError?.code === 'ENOENT' ? 'validator_not_found' : 'spawn_failed',
      message:
        run.spawnError?.code === 'ENOENT'
          ? `${backend} is unavailable because ${executable} is not installed or not on PATH.`
          : `${backend} could not start: ${run.spawnError?.message ?? 'unknown error'}`,
      executed: false,
      retryable: false,
    });
  }

  if (run.aborted || run.timedOut || run.terminatedBySignal) {
    return toolFailure(run.aborted ? 'cancelled' : 'interrupted', operation, resource, {
      reason: run.aborted ? 'cancelled_by_user' : run.timedOut ? 'timeout' : 'terminated_by_signal',
      message: run.aborted
        ? 'The code test was cancelled.'
        : run.timedOut
          ? 'The code test timed out before the test result could be established.'
          : `The code test was terminated by ${run.terminatedBySignal}.`,
      executed: true,
      retryable: !run.aborted,
    });
  }

  return undefined;
}

const MAX_FAILED_TEST_OUTPUT_CHARS = 4_000;
const MAX_NODE_TEST_FAILURE_OUTPUT_CHARS = 4_000;

function boundedNodeFailureOutput(output: string): string | undefined {
  const normalized = output.trim();

  if (!normalized) {
    return undefined;
  }

  if (normalized.length <= MAX_NODE_TEST_FAILURE_OUTPUT_CHARS) {
    return normalized;
  }

  return `${normalized.slice(0, MAX_NODE_TEST_FAILURE_OUTPUT_CHARS)}\n[Node test failure output truncated]`;
}

function parseFailedTests(output: string): FailedCodeTest[] {
  const failedNames = new Set<string>();
  const outputByName = new Map<string, string>();
  const lines = output.split(/\r?\n/);

  for (const line of lines) {
    const match = /^\s*test\s+(.+?)\s+\.\.\.\s+FAILED\s*$/.exec(line);

    if (match?.[1]) {
      failedNames.add(match[1]);
    }
  }

  for (let index = 0; index < lines.length; index += 1) {
    const header = /^----\s+(.+?)\s+stdout\s+----\s*$/.exec(lines[index]);

    if (!header?.[1] || !failedNames.has(header[1])) {
      continue;
    }

    const section: string[] = [];

    for (let cursor = index + 1; cursor < lines.length; cursor += 1) {
      const line = lines[cursor];

      if (/^----\s+.+?\s+stdout\s+----\s*$/.test(line) || /^failures:\s*$/.test(line) || /^test result:/.test(line)) {
        break;
      }

      section.push(line);
    }

    const captured = section.join('\n').trim();

    if (captured) {
      outputByName.set(header[1], boundFailedTestOutput(captured));
    }
  }

  return [...failedNames].map((name) => ({
    name,
    ...(outputByName.has(name) ? { output: outputByName.get(name) } : {}),
  }));
}

function boundFailedTestOutput(output: string): string {
  if (output.length <= MAX_FAILED_TEST_OUTPUT_CHARS) {
    return output;
  }

  return `${output.slice(0, MAX_FAILED_TEST_OUTPUT_CHARS)}\n[failed test output truncated]`;
}

function failureMessage(
  packageName: string,
  failedTests: FailedCodeTest[],
  diagnostics: { severity: string }[],
): string {
  if (failedTests.length > 0) {
    return `${failedTests.length} test(s) failed while testing Cargo package "${packageName}".`;
  }

  if (diagnostics.length > 0) {
    return `Cargo package "${packageName}" could not complete its tests because compilation produced ${diagnostics.length} error diagnostic(s).`;
  }

  return `Cargo package "${packageName}" did not complete its tests successfully.`;
}

function formatResults(results: CodeTestResult[]): string {
  return results
    .map((result) => {
      const lines = [
        `${result.requestedPaths.join(', ')}: ${result.status}`,
        `Executed test scope: ${result.executionScope}`,
        result.message,
      ];

      for (const failedTest of result.failedTests) {
        lines.push(`failed test: ${failedTest.name}`);

        if (failedTest.output) {
          lines.push(failedTest.output);
        }
      }

      for (const diagnostic of result.diagnostics) {
        const location =
          diagnostic.line === undefined
            ? diagnostic.path
            : `${diagnostic.path}:${diagnostic.line}${diagnostic.column === undefined ? '' : `:${diagnostic.column}`}`;

        lines.push(
          `${diagnostic.severity}: ${location}: ${diagnostic.code ? `[${diagnostic.code}] ` : ''}${diagnostic.message}`,
        );
      }

      return lines.join('\n');
    })
    .join('\n\n');
}

function isError(severity: string): boolean {
  return severity === 'error' || severity === 'failure-note';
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
