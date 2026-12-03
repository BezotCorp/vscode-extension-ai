import { describe, expect, it } from 'vitest';
import { isolatedProcessOptions } from '../local/process/isolated_process_options';
import type { ProcessIsolationMode } from '../local/process/process_isolation_mode';
import type { ProcessRunOptions } from '../local/process/process_run_options';

function options(mode: ProcessIsolationMode): ProcessRunOptions {
  return {
    executable: 'cargo',
    args: ['test', '--locked'],
    cwd: '/workspace/project',
    env: { PATH: '/usr/bin' },
    timeoutMs: 10000,
    isolation: {
      mode,
      workspace: '/workspace/project',
    },
  };
}

describe('isolatedProcessOptions', () => {
  it('preserves ordinary execution when isolation is disabled', () => {
    const input = options('disabled');

    expect(isolatedProcessOptions(input, 'linux')).toBe(input);
    expect(isolatedProcessOptions(input, 'win32')).toBe(input);
  });

  it.skipIf(process.platform === 'win32')('wraps execution with a read-only host and writable workspace', () => {
    const result = isolatedProcessOptions(options('workspace'), 'linux');

    expect(result.executable).toBe('/usr/bin/bwrap');
    expect(result.args).toEqual(
      expect.arrayContaining(['--ro-bind', '--bind', '/workspace/project', '--unshare-pid', '--die-with-parent']),
    );
    expect(result.args.slice(-4)).toEqual(['--', 'cargo', 'test', '--locked']);
    expect(result.args).not.toContain('--unshare-net');
  });

  it.skipIf(process.platform === 'win32')('isolates the network when requested', () => {
    const result = isolatedProcessOptions(options('workspaceOffline'), 'linux');

    expect(result.args).toContain('--unshare-net');
  });

  it('rejects unsupported operating systems without falling back', () => {
    expect(() => isolatedProcessOptions(options('workspace'), 'win32')).toThrow();

    expect(() => isolatedProcessOptions(options('workspace'), 'darwin')).toThrow();
  });

  it.skipIf(process.platform === 'win32')('rejects working directories outside the workspace', () => {
    expect(() => isolatedProcessOptions({ ...options('workspace'), cwd: '/outside' }, 'linux')).toThrow();
  });

  it.skipIf(process.platform === 'win32')('rejects a writable filesystem root', () => {
    expect(() =>
      isolatedProcessOptions(
        {
          ...options('workspace'),
          isolation: {
            mode: 'workspace',
            workspace: '/',
          },
        },
        'linux',
      ),
    ).toThrow();
  });

  it.skipIf(process.platform === 'win32')('preserves program arguments without shell interpretation', () => {
    const args = ['$(unexpected)', ';', 'a b', '--bind'];
    const result = isolatedProcessOptions({ ...options('workspace'), args }, 'linux');

    expect(result.args.slice(-args.length)).toEqual(args);
  });
});
