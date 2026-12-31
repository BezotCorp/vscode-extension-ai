import { execFile } from 'node:child_process';
import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { promisify } from 'node:util';

export async function prepareTestEnvironment(...args: string[]): Promise<string> {
  const executable = process.env.TEST_ENVIRONMENT_PREPARER;

  if (!executable) {
    throw new Error('TEST_ENVIRONMENT_PREPARER is not configured; run scripts/tests/test-integration.sh');
  }

  // Cargo runs binaries; the default RAM mount may be noexec.
  const { stdout } = await promisify(execFile)(executable, args, {
    encoding: 'utf8',
    env: { ...process.env, TEST_RAM_ROOT: process.env.TEST_RAM_ROOT ?? os.tmpdir() },
  });
  const root = stdout.trim();

  if (!path.isAbsolute(root) || !(await fs.stat(root)).isDirectory()) {
    throw new Error('Invalid test environment preparer output');
  }

  return fs.realpath(root);
}
