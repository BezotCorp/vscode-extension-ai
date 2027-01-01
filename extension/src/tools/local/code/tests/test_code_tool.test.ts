import { describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../../../tests/support/fake_vscode')).fakeVscode);

import type { SecurityService } from '../../../security_service';
import { TestCodeTool } from '../test_code_tool';

const guard = {
  authorize: vi.fn(async (..._args: unknown[]) => undefined),
};

const asGuard = () => guard as unknown as SecurityService;

describe('TestCodeTool', () => {
  it('follows the tool permission convention for project-controlled execution', () => {
    const tool = new TestCodeTool(asGuard());

    expect(tool).toMatchObject({
      permissionDefault: 'ask',
      requiresTrust: true,
      readOnlyCompatible: false,
    });
  });
});
