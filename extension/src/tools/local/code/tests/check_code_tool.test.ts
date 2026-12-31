import { describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../../../tests/support/fake_vscode')).fakeVscode);

import type { ToolAccessGuard } from '../../../tool_access_guard';
import { CheckCodeTool } from '../check_code_tool';

const guard = {
  authorize: vi.fn(async (..._args: unknown[]) => undefined),
};

const asGuard = () => guard as unknown as ToolAccessGuard;

describe('CheckCodeTool', () => {
  it('follows the tool permission convention for project-controlled execution', () => {
    const tool = new CheckCodeTool(asGuard());

    expect(tool).toMatchObject({
      permissionDefault: 'ask',
      requiresTrust: true,
      readOnlyCompatible: false,
    });
  });
});
