import * as path from 'node:path';
import * as vscode from 'vscode';

import { baseEnvironment } from '../tools/base_environment';
import { runProcess } from '../tools/local/process/run_process';
import type { RepositoryContext } from './repository_context';

const GIT_TIMEOUT_MS = 5_000;
const MAX_HOOK_BYTES = 64 * 1024;

export async function collectRepositoryContext(): Promise<RepositoryContext | undefined> {
  const folder = vscode.workspace.workspaceFolders?.find((candidate) => candidate.uri.scheme === 'file');

  if (!folder) {
    return undefined;
  }

  const root = folder.uri.fsPath;
  const hooksDirectory = vscode.Uri.file(path.join(root, '.githooks'));
  const installer = vscode.Uri.joinPath(hooksDirectory, 'install');
  const preCommit = vscode.Uri.joinPath(hooksDirectory, 'pre-commit');
  const prePush = vscode.Uri.joinPath(hooksDirectory, 'pre-push');

  const [hasInstaller, hasPreCommit, hasPrePush] = await Promise.all([
    isFile(installer),
    isFile(preCommit),
    isFile(prePush),
  ]);

  const declared = hasInstaller && (hasPreCommit || hasPrePush);

  if (!declared) {
    return { root };
  }

  const active = await hooksAreActive(root);

  if (!active) {
    return {
      root,
      hooks: {
        declared: true,
        active: false,
        installationAvailable: true,
      },
    };
  }

  const effects = (
    await Promise.all([
      hasPreCommit ? describeHook(preCommit, 'pre-commit') : undefined,
      hasPrePush ? describeHook(prePush, 'pre-push') : undefined,
    ])
  ).filter((effect): effect is string => effect !== undefined);

  return {
    root,
    hooks: {
      declared: true,
      active: true,
      ...(effects.length > 0 ? { effects } : {}),
    },
  };
}

async function hooksAreActive(root: string): Promise<boolean> {
  const run = await runProcess({
    executable: 'git',
    args: ['-c', 'core.pager=cat', 'config', '--local', '--get', 'core.hooksPath'],
    cwd: root,
    env: baseEnvironment(),
    timeoutMs: GIT_TIMEOUT_MS,
  });

  if (!run.started || run.exitCode !== 0) {
    return false;
  }

  const configured = run.stdout.trim();

  if (!configured) {
    return false;
  }

  return samePath(path.resolve(root, configured), path.join(root, '.githooks'));
}

async function describeHook(uri: vscode.Uri, name: string): Promise<string | undefined> {
  const text = await readSmallText(uri);

  if (text === undefined) {
    return `${name} validation is active`;
  }

  const effects: string[] = [];

  if (/\bstandardizer\s+fix\b/.test(text)) {
    effects.push('repository-managed formatting and fixes');
  }

  if (/\b(test|test-integration|vitest|cargo\s+test|pytest|phpunit)\b/i.test(text)) {
    effects.push('tests and validation');
  }

  if (effects.length === 0) {
    return `${name} repository automation is active`;
  }

  return `${name}: ${effects.join(', ')}`;
}

async function readSmallText(uri: vscode.Uri): Promise<string | undefined> {
  try {
    const stat = await vscode.workspace.fs.stat(uri);

    if (!(stat.type & vscode.FileType.File) || stat.size > MAX_HOOK_BYTES) {
      return undefined;
    }

    return new TextDecoder().decode(await vscode.workspace.fs.readFile(uri));
  } catch {
    return undefined;
  }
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
