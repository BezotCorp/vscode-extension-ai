import type { ChildProcess } from 'node:child_process';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { windowsPlatform } from '../run_process_windows';

describe.runIf(process.platform === 'win32')('windowsPlatform', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('does not detach the program', () => {
    expect(windowsPlatform.detached).toBe(false);
  });

  it('signals the program itself, not a process group', () => {
    const kill = vi.spyOn(process, 'kill').mockImplementation(() => true);
    const child = { pid: 42, kill: vi.fn() };

    windowsPlatform.terminate(child as unknown as ChildProcess, 'SIGTERM');

    expect(child.kill).toHaveBeenCalledWith('SIGTERM');
    expect(kill).not.toHaveBeenCalled();
  });
});
