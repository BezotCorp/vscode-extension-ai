import { describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../../../tests/support/fake_vscode')).fakeVscode);

import type { ToolAccessGuard } from '../../../tool_access_guard';
import { FormatCodeTool } from '../format_code_tool';

const guard = {
  authorize: vi.fn(async (..._args: unknown[]) => undefined),
};

const asGuard = () => guard as unknown as ToolAccessGuard;

describe('FormatCodeTool', () => {
  it('has the mutating security profile required by direct formatting', () => {
    const tool = new FormatCodeTool(asGuard());

    expect(tool.permissionDefault).toBe('ask');
    expect(tool.requiresTrust).toBe(true);
    expect(tool.readOnlyCompatible).toBe(false);
    expect(tool.editsFiles).toBe(true);
  });
});
