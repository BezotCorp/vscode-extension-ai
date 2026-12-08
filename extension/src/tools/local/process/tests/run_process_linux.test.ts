import type { ChildProcess } from 'node:child_process';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { linuxPlatform } from '../run_process_linux';

// Also run on macOS.
describe.skipIf(process.platform === 'win32')('linuxPlatform', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('starts the program in its own process group', () => {
    expect(linuxPlatform.detached).toBe(true);
  });

  it('signals the whole process group', () => {
    const kill = vi.spyOn(process, 'kill').mockImplementation(() => true);
    const child = { pid: 42, kill: vi.fn() };

    linuxPlatform.terminate(child as unknown as ChildProcess, 'SIGTERM');

    expect(kill).toHaveBeenCalledWith(-42, 'SIGTERM');
    expect(child.kill).not.toHaveBeenCalled();
  });
});
