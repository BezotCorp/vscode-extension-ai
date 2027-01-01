import { describe, expect, it, vi } from 'vitest';

import { runProcess } from '../../process/run_process_common';
import { runNodeScriptLinux } from '../run_node_script_linux';

vi.mock('../../process/run_process_common', () => ({ runProcess: vi.fn() }));

// Also run on macOS.
describe.skipIf(process.platform === 'win32')('runNodeScriptLinux', () => {
  it('starts the package manager directly', () => {
    const options = { executable: 'npm', args: ['run', 'test'], cwd: '/project', env: {}, timeoutMs: 1 };

    runNodeScriptLinux(options);

    expect(runProcess).toHaveBeenCalledWith(options);
  });
});
