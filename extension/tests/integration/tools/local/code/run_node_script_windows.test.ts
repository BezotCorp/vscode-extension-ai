import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { runNodeScriptWindows } from '../../../../../src/tools/local/code/run_node_script_windows';
import { runProcess } from '../../../../../src/tools/local/process/run_process_common';

vi.mock('../../../../../src/tools/local/process/run_process_common', () => ({ runProcess: vi.fn() }));

let bin: string;

const start = (env: Record<string, string> = {}) =>
  runNodeScriptWindows({
    executable: 'npm',
    args: ['run', 'test'],
    cwd: bin,
    env: { PATH: bin, ...env },
    timeoutMs: 1,
  });

describe.runIf(process.platform === 'win32')('runNodeScriptWindows', () => {
  beforeEach(async () => {
    vi.clearAllMocks();
    bin = await fs.mkdtemp(path.join(os.tmpdir(), 'bezotcorp-windows-script-'));
  });

  afterEach(async () => {
    await fs.rm(bin, { recursive: true, force: true });
  });

  it('starts a .cmd package manager through cmd.exe', async () => {
    await fs.writeFile(path.join(bin, 'npm.cmd'), '');

    await start({ COMSPEC: 'the-shell' });

    expect(runProcess).toHaveBeenCalledWith(
      expect.objectContaining({
        executable: 'the-shell',
        args: ['/d', '/c', 'npm', 'run', 'test'],
        env: expect.objectContaining({ NoDefaultCurrentDirectoryInExePath: '1' }),
      }),
    );
  });

  it('starts an .exe package manager directly', async () => {
    await fs.writeFile(path.join(bin, 'npm.exe'), '');

    await start();

    expect(runProcess).toHaveBeenCalledWith(
      expect.objectContaining({ executable: path.join(bin, 'npm.exe'), args: ['run', 'test'] }),
    );
  });

  it('leaves a missing package manager to be reported as not found', async () => {
    await start();

    expect(runProcess).toHaveBeenCalledWith(expect.objectContaining({ executable: 'npm', args: ['run', 'test'] }));
  });
});
