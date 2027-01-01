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
  const configuredStorage = process.env.TEST_RAM_ROOT ?? os.tmpdir();

  if (!path.isAbsolute(configuredStorage)) {
    throw new Error('TEST_RAM_ROOT must be absolute');
  }

  const storage = await fs.realpath(configuredStorage);
  const { stdout } = await promisify(execFile)(executable, args, {
    encoding: 'utf8',
    env: { ...process.env, TEST_RAM_ROOT: storage },
  });
  const root = stdout.trim();

  if (!path.isAbsolute(root) || !/^test-environment-\d+-\d+-\d+$/.test(path.basename(root))) {
    throw new Error('Invalid test environment preparer output');
  }

  const metadata = await fs.lstat(root);
  const canonical = await fs.realpath(root);

  if (
    !metadata.isDirectory() ||
    metadata.isSymbolicLink() ||
    path.relative(storage, path.dirname(canonical)) !== '' ||
    path.basename(canonical) !== path.basename(root)
  ) {
    throw new Error('Test environment is not an allocated child of the configured storage');
  }

  return canonical;
}
