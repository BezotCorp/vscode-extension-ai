import * as os from 'node:os';
import { describe, expect, it } from 'vitest';

import { baseEnvironment } from '../../../../../src/tools/base_environment';
import { runProcess } from '../../../../../src/tools/local/process/run_process_common';

const run = (executable: string, args: string[], timeoutMs = 10_000) =>
  runProcess({ executable, args, cwd: os.tmpdir(), env: baseEnvironment(), timeoutMs });

describe('runProcess', () => {
  it('returns the output and exit code of a program', async () => {
    const result = await run(process.execPath, ['-e', 'process.stdout.write("done"); process.exit(3)']);

    expect(result).toMatchObject({ started: true, exitCode: 3, stdout: 'done', timedOut: false });
  });

  it('reports a program that does not exist as not started', async () => {
    const result = await run('bezotcorp-missing-program', []);

    expect(result.started).toBe(false);
    expect(result.spawnError?.code).toBe('ENOENT');
  });

  it('stops a program that runs past its timeout', async () => {
    const result = await run(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], 200);

    expect(result.timedOut).toBe(true);
  });
});
