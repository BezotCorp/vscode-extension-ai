import * as fs from 'node:fs/promises';
import * as path from 'node:path';

import { writeFakeManagerLinux } from './fake_manager_linux';
import { writeFakeManagerWindows } from './fake_manager_windows';

// Creates a folder holding a stand-in for npm or pnpm, to put first on PATH.
export async function createFakeManager(base: string, name: 'npm' | 'pnpm'): Promise<string> {
  const bin = path.join(base, 'bin');
  const write = process.platform === 'win32' ? writeFakeManagerWindows : writeFakeManagerLinux;

  await fs.mkdir(bin, { recursive: true });
  await write(bin, name);

  return bin;
}
