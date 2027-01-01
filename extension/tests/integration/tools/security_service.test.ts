import * as fs from 'node:fs/promises';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type * as vscode from 'vscode';

const human = vi.hoisted(() => ({
  answers: [] as (string | (() => string))[],
  requests: [] as string[],
}));

const systemBackend = vi.hoisted(() => ({
  run: vi.fn<typeof import('../../../src/tools/local/process/run_process_common').runProcess>(),
}));

vi.mock('vscode', async () => {
  const { fakeVscode } = await import('../../support/fake_vscode');

  return {
    ...fakeVscode,
    window: {
      ...fakeVscode.window,
      showWarningMessage: async (_title: string, options: { detail: string }) => {
        human.requests.push(options.detail);
        const answer = human.answers.shift();

        return typeof answer === 'function' ? answer() : answer;
      },
      showInputBox: async () => undefined,
    },
  };
});

vi.mock('../../../src/i18n', () => ({
  t: (key: string, params?: Record<string, unknown>) => (params ? `${key}:${JSON.stringify(params)}` : key),
}));

vi.mock('../../../src/tools/local/process/run_process_common', () => ({
  runProcess: systemBackend.run,
}));

import { PermissionStore } from '../../../src/permissions';
import { CheckCodeTool } from '../../../src/tools/local/code/check_code_tool';
import { FormatCodeTool } from '../../../src/tools/local/code/format_code_tool';
import { TestCodeTool } from '../../../src/tools/local/code/test_code_tool';
import { ToolAccessGuard } from '../../../src/tools/tool_access_guard';
import { openFolder } from '../../support/fake_vscode';
import { prepareTestEnvironment } from '../../support/test_environment';

let systemFilesystem: string;
let systemCargo: string;
let systemSecurity: ToolAccessGuard;
let humanPermissions: PermissionStore;

describe('security service for AI project operations', () => {
  beforeEach(async () => {
    systemFilesystem = await prepareTestEnvironment('filesystem', 'permissions');
    systemCargo = await prepareTestEnvironment('rust', 'cargo', 'workspace');

    openFolder(path.join(systemFilesystem, 'workspace'));

    human.answers = [];
    human.requests = [];
    systemBackend.run.mockReset();
    systemBackend.run.mockRejectedValue(new Error('Unexpected backend execution'));

    humanPermissions = new PermissionStore({
      keys: () => [],
      get: (_key: string, fallback?: unknown) => fallback,
      update: async () => undefined,
    } as unknown as vscode.Memento);

    systemSecurity = new ToolAccessGuard(humanPermissions, () => 'auto');
  });

  afterEach(async () => {
    if (systemFilesystem) {
      await fs.rm(systemFilesystem, { recursive: true, force: true });
    }

    if (systemCargo) {
      await fs.rm(systemCargo, { recursive: true, force: true });
    }
  });

  it.each([CheckCodeTool, TestCodeTool, FormatCodeTool])(
    'asks before running Cargo on an outside target (%s)',
    async (AiTool) => {
      const aiTool = new AiTool(systemSecurity);
      const requestedPath = path.join(systemCargo, 'domain', 'src', 'lib.rs');

      human.answers.push('dialog.button.no');

      await expect(aiTool.execute({ paths: [requestedPath] })).rejects.toMatchObject({
        reason: 'user_refused',
      });

      expect(human.requests).toHaveLength(1);
      expect(human.requests[0]).toContain('dialog.reason.outside');
      expect(systemBackend.run).not.toHaveBeenCalled();
    },
  );

  it('does not trust a caller-assigned window boundary', async () => {
    const target = {
      path: path.join(systemFilesystem, 'outside', 'document.txt'),
      isDirectory: false,
      boundary: { kind: 'currentWindow', root: path.join(systemFilesystem, 'workspace') },
    };

    human.answers.push('dialog.button.no');

    await expect(
      systemSecurity.authorize({
        tool: new CheckCodeTool(systemSecurity),
        operation: 'project',
        action: 'check outside code',
        resources: [target],
      }),
    ).rejects.toMatchObject({
      reason: 'user_refused',
    });

    expect(human.requests[0]).toContain('dialog.reason.outside');
  });

  it('does not treat a detected Cargo workspace as an authorization', async () => {
    openFolder(path.join(systemCargo, 'domain'));

    human.answers.push('dialog.button.no');

    await expect(
      new CheckCodeTool(systemSecurity).execute({
        paths: [path.join(systemCargo, 'application', 'src', 'lib.rs')],
      }),
    ).rejects.toMatchObject({
      reason: 'user_refused',
    });

    expect(human.requests[0]).toContain('dialog.reason.structural');
    expect(systemBackend.run).not.toHaveBeenCalled();
  });

  it('checks the current human policy before Cargo metadata', async () => {
    openFolder(systemCargo);

    await humanPermissions.set('check_code', 'deny', 'currentSession');

    await expect(
      new CheckCodeTool(systemSecurity).execute({
        paths: ['domain/src/lib.rs'],
      }),
    ).rejects.toMatchObject({
      reason: 'denied_by_policy',
    });

    expect(human.requests).toHaveLength(0);
    expect(systemBackend.run).not.toHaveBeenCalled();
  });

  it('requires authorization for the actual native formatting package before Cargo runs', async () => {
    openFolder(path.join(systemCargo, 'domain', 'src'));

    human.answers.push('dialog.button.no');

    await expect(
      new FormatCodeTool(systemSecurity).execute({
        paths: ['lib.rs'],
      }),
    ).rejects.toMatchObject({
      reason: 'user_refused',
    });

    expect(systemBackend.run).not.toHaveBeenCalled();
    expect(human.requests[0]).toContain('dialog.reason.structural');
    expect(human.requests[0]).toContain(JSON.stringify(path.join(systemCargo, 'domain')).slice(1, -1));
  });

  it('rechecks the selected window after a human decision', async () => {
    const aiTool = new CheckCodeTool(systemSecurity);

    await humanPermissions.set(aiTool.id, 'ask', 'currentSession');

    openFolder(systemCargo);

    human.answers.push(() => {
      openFolder(path.join(systemFilesystem, 'workspace'));

      return 'dialog.button.yes';
    });

    await expect(
      aiTool.execute({
        paths: ['domain/src/lib.rs'],
      }),
    ).rejects.toMatchObject({
      reason: 'resource_changed',
    });

    expect(systemBackend.run).not.toHaveBeenCalled();
  });
});
