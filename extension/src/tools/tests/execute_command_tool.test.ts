import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('./support/fake_vscode')).fakeVscode);

import { ExecuteCommandTool } from '../local/process/execute_command_tool';
import type { ToolAccessGuard } from '../tool_access_guard';
import { openFolder } from './support/fake_vscode';

describe('execute_command', () => {
  let base: string;
  const authorize = vi.fn(async () => undefined);
  const guard = { authorize } as unknown as ToolAccessGuard;

  beforeEach(async () => {
    authorize.mockClear();
    base = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'bezotcorp-command-')));
    openFolder(base);
  });

  afterEach(async () => {
    await fs.rm(base, { recursive: true, force: true });
  });

  it('executes a program after authorization', async () => {
    const tool = new ExecuteCommandTool(guard);
    const result = await tool.execute({
      executable: process.execPath,
      args: ['-e', 'console.log("hello")'],
    });

    expect(authorize).toHaveBeenCalledTimes(1);
    expect(result.status).toBe('success');
    expect(result.content).toContain('hello');
  });

  it('reports a nonzero exit code', async () => {
    const result = await new ExecuteCommandTool(guard).execute({
      executable: process.execPath,
      args: ['-e', 'process.exit(7)'],
    });

    expect(result).toMatchObject({
      status: 'error',
      executed: true,
      details: { exitCode: 7 },
    });
  });

  it('rejects a working directory outside the workspace', async () => {
    const result = await new ExecuteCommandTool(guard).execute({
      executable: process.execPath,
      working_directory: '..',
    });

    expect(result.executed).toBe(false);
    expect(authorize).not.toHaveBeenCalled();
  });

  it('does not execute when authorization fails', async () => {
    const target = path.join(base, 'unexpected.txt');
    authorize.mockRejectedValueOnce(new Error('Permission refused'));

    await expect(
      new ExecuteCommandTool(guard).execute({
        executable: process.execPath,
        args: ['-e', 'require("node:fs").writeFileSync(process.argv[1], "unexpected")', target],
      }),
    ).rejects.toThrow('Permission refused');

    await expect(fs.stat(target)).rejects.toThrow();
  });

  it('does not start an already cancelled execution', async () => {
    const controller = new AbortController();
    controller.abort();

    const result = await new ExecuteCommandTool(guard).execute(
      { executable: process.execPath },
      { signal: controller.signal },
    );

    expect(result.executed).toBe(false);
    expect(result.status).toBe('cancelled');
  });
});
