import * as fs from 'node:fs/promises';
import * as path from 'node:path';

import type { ProcessRunOptions } from '../process/process_run_options';
import { runProcess } from '../process/run_process_common';

const WINDOWS_EXTENSIONS = ['.exe', '.cmd', '.bat'];

// npm and pnpm are often `.cmd` files, which only cmd.exe can start. The arguments must stay fixed words: cmd.exe
// would interpret special characters in them.
export async function runNodeScriptWindows(options: ProcessRunOptions) {
  const found = await findOnPath(options.executable, options.env.PATH ?? '');

  // A missing program is left to spawn, which reports it as not found.
  if (!found || found.toLowerCase().endsWith('.exe')) {
    return runProcess({ ...options, executable: found ?? options.executable });
  }

  return runProcess({
    ...options,
    executable: options.env.COMSPEC ?? 'cmd.exe',
    args: ['/d', '/c', options.executable, ...options.args],
    // Stops cmd.exe from preferring a program of the same name inside the working directory.
    env: { ...options.env, NoDefaultCurrentDirectoryInExePath: '1' },
  });
}

async function findOnPath(name: string, searchPath: string): Promise<string | undefined> {
  for (const directory of searchPath.split(path.delimiter).filter((entry) => path.isAbsolute(entry))) {
    for (const extension of WINDOWS_EXTENSIONS) {
      const candidate = path.join(directory, `${name}${extension}`);

      try {
        await fs.access(candidate);
        return candidate;
      } catch {
        // Not in this folder.
      }
    }
  }

  return undefined;
}
