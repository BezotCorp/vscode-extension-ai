import * as path from 'node:path';
import * as vscode from 'vscode';
import { resolvePath, resourcePath } from '../../../workspace';
import type { CodePathPlan } from './code_path_plan';
import { isNodeSourcePath, resolveNodeContext } from './node_project';

export async function resolveCodePathPlan(
  inputPath: string,
): Promise<CodePathPlan | { status: 'failed'; message: string }> {
  let resolved: Awaited<ReturnType<typeof resolvePath>>;

  try {
    resolved = await resolvePath(inputPath);
  } catch (error) {
    return { status: 'failed', message: error instanceof Error ? error.message : String(error) };
  }

  if (resolved.uri.scheme !== 'file') {
    return { status: 'failed', message: `"${inputPath}" is not backed by a local filesystem path.` };
  }

  let stat: vscode.FileStat;

  try {
    stat = await vscode.workspace.fs.stat(resolved.uri);
  } catch {
    return { status: 'failed', message: `"${inputPath}" does not exist or cannot be inspected.` };
  }

  const isDirectory = Boolean(stat.type & vscode.FileType.Directory);
  const isFile = Boolean(stat.type & vscode.FileType.File);

  if (!isDirectory && !isFile) {
    return { status: 'failed', message: `"${inputPath}" is neither a file nor a directory.` };
  }

  const absolute = path.normalize(resolved.uri.fsPath);
  const target = { absolute, display: resourcePath(resolved.uri), isDirectory };

  if (isFile && path.extname(absolute).toLowerCase() === '.rs') {
    const metadataDirectory = path.dirname(absolute);

    const packageRoot = await findCargoPackageRoot(metadataDirectory);

    return packageRoot === undefined
      ? { status: 'failed', message: 'The Rust package root could not be established. No Cargo command was executed.' }
      : { ...target, kind: 'rust', metadataDirectory, packageRoot };
  }

  if (isFile && !isNodeSourcePath(absolute)) {
    return { status: 'failed', message: `"${inputPath}" is not a supported Rust or Node source file.` };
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
    return { ...target, kind: 'node', node: node.context };
  }

  if (isDirectory) {
    const packageRoot = await findCargoPackageRoot(absolute);

    if (packageRoot === undefined) {
      return node;
    }

    return {
      ...target,
      kind: 'rust',
      metadataDirectory: absolute,
      packageRoot,
      fallbackMessage: node.message,
    };
  }

  return node;
}

// Reads manifests only: no Cargo command runs before the package it would act on is authorized.
async function findCargoPackageRoot(start: string): Promise<string | undefined> {
  for (let current = start; ; current = path.dirname(current)) {
    try {
      const bytes = await vscode.workspace.fs.readFile(vscode.Uri.file(path.join(current, 'Cargo.toml')));

      if (/^\s*(?:\[package\]|package\.name\s*=)/m.test(new TextDecoder().decode(bytes))) {
        return (await resolvePath(current)).uri.fsPath;
      }

      // An existing virtual or unsupported manifest is not a package in an ancestor.
      return undefined;
    } catch (error) {
      const code = (error as { code?: string } | null)?.code;

      if (code !== 'FileNotFound' && code !== 'ENOENT') {
        return undefined;
      }
    }

    if (path.dirname(current) === current) {
      return undefined;
    }
  }
}
