import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { NodeContext } from '../node_project';
import { runNodeCheck, runNodeTest } from '../run_node_script_common';
import { runNodeScriptLinux } from '../run_node_script_linux';
import { runNodeScriptWindows } from '../run_node_script_windows';

vi.mock('../run_node_script_linux', () => ({ runNodeScriptLinux: vi.fn() }));
vi.mock('../run_node_script_windows', () => ({ runNodeScriptWindows: vi.fn() }));

const context = { packageManager: 'pnpm', package: { root: '/project' } } as unknown as NodeContext;
const windows = process.platform === 'win32';
const launcher = windows ? runNodeScriptWindows : runNodeScriptLinux;
const otherLauncher = windows ? runNodeScriptLinux : runNodeScriptWindows;

describe('runNodeScript', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it('runs the script from the package folder with the launcher of this system', () => {
    runNodeCheck(context, 'typecheck');

    expect(launcher).toHaveBeenCalledWith(
      expect.objectContaining({
        executable: 'pnpm',
        args: ['run', 'typecheck'],
        cwd: '/project',
        timeoutMs: 120_000,
      }),
    );
    expect(otherLauncher).not.toHaveBeenCalled();
  });

  it('gives tests more time than checks', () => {
    runNodeTest(context, 'test');

    expect(launcher).toHaveBeenCalledWith(expect.objectContaining({ args: ['run', 'test'], timeoutMs: 300_000 }));
  });
});
