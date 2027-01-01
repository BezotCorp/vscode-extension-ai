import * as fs from 'node:fs/promises';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../support/fake_vscode')).fakeVscode);
vi.mock('../../../src/i18n', () => ({
  t: (key: string, params?: Record<string, unknown>) => (params ? `${key}:${JSON.stringify(params)}` : key),
  isMessageKey: (key: string) => key === 'toolSummary.read_file',
}));

import type { McpManager } from '../../../src/mcp';
import type { ToolPermissionInfo } from '../../../src/permissions';
import { listToolPermissions } from '../../../src/tools/list_tool_permissions';
import { FileToolServices } from '../../../src/tools/local';
import type { SecurityService } from '../../../src/tools/security_service';
import { openFolder } from '../../support/fake_vscode';
import { prepareTestEnvironment } from '../../support/test_environment';

let base: string;
let files: FileToolServices;
const guard = (reasons: Record<string, string> = {}) =>
  ({
    assertReadable: async () => undefined,
    assertPath: async () => undefined,
    unavailableReason: (tool: { id: string }) => reasons[tool.id],
  }) as unknown as SecurityService;

describe('the tools the extension provides', () => {
  beforeEach(async () => {
    base = await prepareTestEnvironment('filesystem', 'tool-registry');
    openFolder(base);
    files = new FileToolServices(path.join(base, 'storage'));
  });

  afterEach(async () => {
    files.dispose();
    await fs.rm(base, { recursive: true, force: true });
  });

  describe('listToolPermissions', () => {
    const mcp = (tools: object[]) => ({ describeTools: async () => tools }) as unknown as McpManager;

    it('lists each tool once under the identity its permission is kept under, grouped, files then git then network', async () => {
      const listed = await listToolPermissions(guard(), mcp([]), files);

      expect(listed.map((tool) => tool.id)).toEqual([
        'read_file',
        'list_files',
        'search_text',
        'create_file',
        'update_file',
        'delete_file',
        'move_file',
        'check_code',
        'format_code',
        'test_code',
        'install_repository_hooks',
        'git_status',
        'git_diff',
        'git_log',
        'git_show',
        'git_branch_list',
        'git_add',
        'git_unstage',
        'git_commit',
        'git_branch_create',
        'git_switch',
        'git_fetch',
        'git_pull',
        'git_push',
        'web_fetch',
      ]);
      expect(listed.find((tool) => tool.id === 'read_file')?.group).toBe('group.files');
      expect(listed.find((tool) => tool.id === 'git_add')?.group).toBe('group.git');
      expect(listed.find((tool) => tool.id === 'install_repository_hooks')?.group).toBe('group.git');
      expect(listed.find((tool) => tool.id === 'web_fetch')?.group).toBe('group.network');
    });

    it('shows the summary written for the user when there is one, and the description of the tool otherwise', async () => {
      const listed = await listToolPermissions(guard(), mcp([]), files);

      expect(listed.find((tool) => tool.id === 'read_file')?.description).toBe('toolSummary.read_file');
      expect(listed.find((tool) => tool.id === 'list_files')?.description).toContain('Lists the useful file structure');
    });

    it('carries the default policy of each tool', async () => {
      const listed = await listToolPermissions(guard(), mcp([]), files);

      expect(listed.find((tool) => tool.id === 'read_file')?.defaultPolicy).toBe('allow');
      expect(listed.find((tool) => tool.id === 'update_file')?.defaultPolicy).toBe('ask');
    });

    it('adds the tools of the MCP servers last, each asking by default and grouped by server', async () => {
      const listed: ToolPermissionInfo[] = await listToolPermissions(
        guard(),
        mcp([{ permissionKey: 'mcp__srv__echo', server: 'srv', name: 'echo', description: 'Echoes' }]),
        files,
      );

      expect(listed.at(-1)).toEqual({
        id: 'mcp__srv__echo',
        name: 'echo',
        description: 'Echoes',
        group: 'group.mcp:{"server":"srv"}',
        defaultPolicy: 'ask',
      });
    });
  });
});
