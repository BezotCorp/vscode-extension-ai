import * as fs from 'node:fs/promises';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type * as vscode from 'vscode';

const human = vi.hoisted(() => ({
  permissionDecisions: [] as (string | undefined)[],
  permissionRequests: [] as { detail: string; choices: string[] }[],
}));

vi.mock('vscode', async () => {
  const { fakeVscode } = await import('../../../../support/fake_vscode');

  return {
    ...fakeVscode,
    window: {
      ...fakeVscode.window,
      showWarningMessage: async (_title: string, options: { detail: string }, ...choices: string[]) => {
        human.permissionRequests.push({ detail: options.detail, choices });

        return human.permissionDecisions.shift();
      },
      showInputBox: async () => undefined,
    },
  };
});

vi.mock('../../../../../src/i18n', () => ({
  t: (key: string, params?: Record<string, unknown>) => (params ? `${key}:${JSON.stringify(params)}` : key),
}));

import { PermissionStore } from '../../../../../src/permissions';
import { DeleteFileTool } from '../../../../../src/tools/local/filesystem/delete_file_tool';
import { DeleteFilesTool } from '../../../../../src/tools/local/filesystem/delete_files_tool';
import { FileVersionTracker } from '../../../../../src/tools/local/filesystem/file_version_tracker';
import { ReadFileTool } from '../../../../../src/tools/local/filesystem/read_file_tool';
import { ToolAccessGuard } from '../../../../../src/tools/tool_access_guard';
import { openFolder } from '../../../../support/fake_vscode';
import { prepareTestEnvironment } from '../../../../support/test_environment';

let systemEnvironment: string | undefined;
let systemWorkspace: string;
let humanPermissionStore: PermissionStore;
let aiReadFileTool: ReadFileTool;
let aiDeleteFileTool: DeleteFileTool;
let aiDeleteFilesTool: DeleteFilesTool;

describe('filesystem permissions across AI operations', () => {
  beforeEach(async () => {
    systemEnvironment = await prepareTestEnvironment('filesystem', 'permissions');
    systemWorkspace = path.join(systemEnvironment, 'workspace');

    openFolder(systemWorkspace);

    human.permissionDecisions = [];
    human.permissionRequests = [];

    const systemMemento = {
      keys: () => [],
      get: (_key: string, fallback?: unknown) => fallback,
      update: async () => undefined,
    } as unknown as vscode.Memento;

    humanPermissionStore = new PermissionStore(systemMemento);

    const systemAccessGuard = new ToolAccessGuard(humanPermissionStore, () => 'auto');

    aiReadFileTool = new ReadFileTool(systemAccessGuard, new FileVersionTracker());

    aiDeleteFileTool = new DeleteFileTool(systemAccessGuard);
    aiDeleteFilesTool = new DeleteFilesTool(aiDeleteFileTool);
  });

  afterEach(async () => {
    if (systemEnvironment !== undefined) {
      await fs.rm(systemEnvironment, { recursive: true, force: true });
      systemEnvironment = undefined;
    }
  });

  it('requires human approval for protected content even in automatic mode', async () => {
    const aiOrdinaryReadResult = await aiReadFileTool.execute({
      path: 'document.txt',
    });

    expect(aiOrdinaryReadResult).toMatchObject({
      status: 'success',
      content: 'Ordinary document\n',
    });
    expect(human.permissionRequests).toHaveLength(0);

    human.permissionDecisions.push('dialog.button.no');

    await expect(aiReadFileTool.execute({ path: '.env' })).rejects.toMatchObject({
      reason: 'user_refused',
    });

    expect(human.permissionRequests).toHaveLength(1);
    expect(human.permissionRequests[0]?.detail).toContain('dialog.reason.protected');
  });

  it('asks before reading protected content through an alias created by the human', async () => {
    const humanAlias = path.join(systemWorkspace, 'alias');

    await fs.symlink(path.join(systemWorkspace, '.ssh'), humanAlias, process.platform === 'win32' ? 'junction' : 'dir');

    human.permissionDecisions.push('dialog.button.no');

    await expect(aiReadFileTool.execute({ path: 'alias/document.txt' })).rejects.toMatchObject({
      reason: 'user_refused',
    });

    expect(human.permissionRequests).toHaveLength(1);
    expect(human.permissionRequests[0]?.detail).toContain('dialog.reason.protected');
  });

  it('requires approval for an alias leading outside the open workspace', async () => {
    const humanAlias = path.join(systemWorkspace, 'outside-alias');

    await fs.symlink(
      path.join(systemWorkspace, '..', 'outside'),
      humanAlias,
      process.platform === 'win32' ? 'junction' : 'dir',
    );

    human.permissionDecisions.push('dialog.button.no');

    await expect(aiReadFileTool.execute({ path: 'outside-alias/document.txt' })).rejects.toMatchObject({
      reason: 'user_refused',
    });

    expect(human.permissionRequests).toHaveLength(1);
  });

  it('prevents the AI from retrying a refused deletion through a batch tool', async () => {
    await humanPermissionStore.set('delete_file', 'ask', 'currentSession');

    human.permissionDecisions.push('dialog.button.no');

    await expect(aiDeleteFileTool.execute({ path: 'removable/document.txt' })).rejects.toMatchObject({
      reason: 'user_refused',
    });

    const aiBatchDeleteResult = await aiDeleteFilesTool.execute({
      files: [{ path: 'removable/document.txt' }],
    });

    expect(aiBatchDeleteResult).toMatchObject({
      status: 'error',
      executed: false,
    });
    expect(human.permissionRequests).toHaveLength(1);

    expect(await fs.readFile(path.join(systemWorkspace, 'removable/document.txt'), 'utf8')).toBe(
      'Removable document\n',
    );
  });

  it('applies a human permission change to the next AI operation', async () => {
    const aiInitialReadResult = await aiReadFileTool.execute({
      path: 'document.txt',
    });

    expect(aiInitialReadResult.status).toBe('success');

    await humanPermissionStore.set('read_file', 'deny', 'currentSession');

    await expect(aiReadFileTool.execute({ path: 'document.txt' })).rejects.toMatchObject({
      reason: 'denied_by_policy',
    });

    expect(human.permissionRequests).toHaveLength(0);
  });

  it('preserves an entire directory when the human refuses deletion of protected descendants', async () => {
    human.permissionDecisions.push('dialog.button.no');

    await expect(aiDeleteFileTool.execute({ path: 'protected' })).rejects.toMatchObject({
      reason: 'user_refused',
    });

    expect(human.permissionRequests).toHaveLength(1);
    expect(human.permissionRequests[0]?.detail).toContain('detail.protectedInside');

    expect(await fs.readFile(path.join(systemWorkspace, 'protected/document.txt'), 'utf8')).toBe(
      'Protected tree document\n',
    );

    expect(await fs.readFile(path.join(systemWorkspace, 'protected/.env'), 'utf8')).toBe(
      'TEST_SECRET=synthetic-tree-secret\n',
    );
  });
});
