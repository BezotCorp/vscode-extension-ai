import * as path from 'node:path';
import * as vscode from 'vscode';

import { baseEnvironment } from '../tools/base_environment';
import { runProcess } from '../tools/local/process/run_process_common';
import type {
  RepositoryAutomationTrigger,
  RepositoryCapability,
  RepositoryCapabilityKind,
} from './repository_capability';
import type { RepositoryContext } from './repository_context';

const GIT_TIMEOUT_MS = 5_000;
const MAX_HOOK_BYTES = 64 * 1024;
const HOOK_CAPABILITY_SOURCE = 'repository-hooks';

type DeclaredHook = {
  uri: vscode.Uri;
  trigger: RepositoryAutomationTrigger;
};

export async function collectRepositoryContext(
  root: string | undefined = vscode.workspace.workspaceFolders?.find((candidate) => candidate.uri.scheme === 'file')
    ?.uri.fsPath,
): Promise<RepositoryContext | undefined> {
  if (root === undefined) {
    return undefined;
  }

  const hooksDirectory = vscode.Uri.file(path.join(root, '.githooks'));
  const installer = vscode.Uri.joinPath(hooksDirectory, 'install');
  const preCommit = vscode.Uri.joinPath(hooksDirectory, 'pre-commit');
  const prePush = vscode.Uri.joinPath(hooksDirectory, 'pre-push');

  const [hasInstaller, hasPreCommit, hasPrePush] = await Promise.all([
    isFile(installer),
    isFile(preCommit),
    isFile(prePush),
  ]);

  const declaredHooks: DeclaredHook[] = [
    ...(hasPreCommit ? [{ uri: preCommit, trigger: 'pre-commit' as const }] : []),
    ...(hasPrePush ? [{ uri: prePush, trigger: 'pre-push' as const }] : []),
  ];

  if (declaredHooks.length === 0) {
    return { root };
  }

  const active = await hooksAreActive(root);
  const capabilities = (await Promise.all(declaredHooks.map((hook) => capabilitiesFromHook(hook, active)))).flat();

  return {
    root,
    hooks: {
      declared: true,
      active,
      installationAvailable: hasInstaller,
    },
    ...(capabilities.length > 0 ? { capabilities } : {}),
  };
}

async function capabilitiesFromHook(hook: DeclaredHook, active: boolean): Promise<RepositoryCapability[]> {
  const text = await readSmallText(hook.uri);

  if (text === undefined) {
    return [];
  }

  const capabilities: RepositoryCapability[] = [];

  if (/\bstandardizer\s+fix\b/.test(text)) {
    capabilities.push({
      kind: 'format',
      source: HOOK_CAPABILITY_SOURCE,
      management: 'repository',
      automation: {
        trigger: hook.trigger,
        active,
      },
    });
  }

  if (/\b(test|test-integration|vitest|cargo\s+test|pytest|phpunit)\b/i.test(text)) {
    capabilities.push(automatedCapability('test', hook.trigger, active));
  }

  if (/\bcargo\s+(check|clippy)\b|\btsc\b|\b(?:pnpm|npm|yarn)\s+(?:run\s+)?(?:lint|check|typecheck)\b/i.test(text)) {
    capabilities.push(automatedCapability('validate', hook.trigger, active));
  }

  return capabilities;
}

function automatedCapability(
  kind: RepositoryCapabilityKind,
  trigger: RepositoryAutomationTrigger,
  active: boolean,
): RepositoryCapability {
  return {
    kind,
    source: HOOK_CAPABILITY_SOURCE,
    automation: {
      trigger,
      active,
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
