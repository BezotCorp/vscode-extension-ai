import { describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../tests/support/fake_vscode')).fakeVscode);
vi.mock('../../i18n', () => ({
  t: (key: string, params?: Record<string, unknown>) => (params ? `${key}:${JSON.stringify(params)}` : key),
}));

import { mcpToolId } from '../mcp_tool';

describe('mcpToolId', () => {
  it('builds an id from the server and the tool, with only characters a model accepts', () => {
    expect(mcpToolId('srv', 'echo')).toBe('mcp__srv__echo');
    expect(mcpToolId('my server', 'a.b/c')).toBe('mcp__my_server__a_b_c');
  });

  it('keeps the id within 64 characters', () => {
    expect(mcpToolId('s', 'x'.repeat(100))).toHaveLength(64);
  });
});
