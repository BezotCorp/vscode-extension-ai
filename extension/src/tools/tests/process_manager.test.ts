import { describe, expect, it } from 'vitest';
import { baseEnvironment } from '../base_environment';
import { ProcessManager } from '../local/process/process_manager';

function options(script: string) {
  return {
    executable: process.execPath,
    args: ['-e', script],
    cwd: process.cwd(),
    env: baseEnvironment(),
    timeoutMs: 10000,
  };
}

describe('ProcessManager', () => {
  it('retains the output and exit status of a completed process', async () => {
    const manager = new ProcessManager();

    try {
      const entry = await manager.start(options('console.log("hello"); process.exitCode = 7;'));

      await entry.completion;

      expect(manager.get(entry.id)).toBe(entry);
      expect(entry.state).toBe('finished');
      expect(entry.result?.exitCode).toBe(7);
      expect(entry.stdout.toString()).toContain('hello');
    } finally {
      await manager.dispose();
    }
  });

  it('stops a running process by its managed ID', async () => {
    const manager = new ProcessManager();

    try {
      const entry = await manager.start(options('setInterval(() => {}, 1000);'));

      expect(entry.state).toBe('running');

      await manager.stop(entry.id);

      expect(entry.state).toBe('finished');
      expect(entry.result?.aborted).toBe(true);
    } finally {
      await manager.dispose();
    }
  });

  it('does not stop an unrelated process ID', async () => {
    const manager = new ProcessManager();

    try {
      expect(await manager.stop('unknown')).toBeUndefined();
    } finally {
      await manager.dispose();
    }
  });

  it('cleans up running processes on disposal', async () => {
    const manager = new ProcessManager();
    const entry = await manager.start(options('setInterval(() => {}, 1000);'));

    await manager.dispose();

    expect(entry.state).toBe('finished');
    expect(manager.list()).toEqual([]);
    await expect(manager.start(options(''))).rejects.toThrow();
  });
});
