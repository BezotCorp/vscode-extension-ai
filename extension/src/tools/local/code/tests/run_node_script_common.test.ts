import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { NodeContext } from '../node_project';
import { runNodeCheck, runNodeTest } from '../run_node_script_common';
import { runNodeScriptLinux } from '../run_node_script_linux';
import { runNodeScriptWindows } from '../run_node_script_windows';

vi.mock('../run_node_script_linux', () => ({ runNodeScriptLinux: vi.fn() }));
vi.mock('../run_node_script_windows', () => ({ runNodeScriptWindows: vi.fn() }));

const context = { packageManager: 'pnpm', package: { root: '/project' } } as unknown as NodeContext;
const platform = process.platform;
const usePlatform = (value: NodeJS.Platform) => Object.defineProperty(process, 'platform', { value });

describe('runNodeScript', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  afterEach(() => {
    usePlatform(platform);
  });

  it('runs the script from the package folder', () => {
    usePlatform('linux');

    runNodeCheck(context, 'typecheck');

    expect(runNodeScriptLinux).toHaveBeenCalledWith(
      expect.objectContaining({
        executable: 'pnpm',
        args: ['run', 'typecheck'],
        cwd: '/project',
        timeoutMs: 120_000,
      }),
    );
    expect(runNodeScriptWindows).not.toHaveBeenCalled();
  });

  it('uses the Windows launcher on Windows, with more time for tests', () => {
    usePlatform('win32');

    runNodeTest(context, 'test');

    expect(runNodeScriptWindows).toHaveBeenCalledWith(
      expect.objectContaining({ args: ['run', 'test'], timeoutMs: 300_000 }),
    );
    expect(runNodeScriptLinux).not.toHaveBeenCalled();
  });
});
