import * as fs from 'node:fs/promises';
import * as path from 'node:path';

// The same behaviour as fake_manager_linux, for Windows. It is called as `<manager> run <script>`.
const SCRIPT = [
  '@echo off',
  'if "%~2"=="test" goto test',
  'for %%s in (check typecheck type-check compile) do if "%~2"=="%%s" goto check',
  'exit /b 9',
  ':check',
  'if not exist check-fails exit /b 0',
  'echo src/index.ts(1,7): error TS2322: Type string is not assignable to type number.',
  'exit /b 2',
  ':test',
  'if not exist test-fails exit /b 0',
  'echo tests failed',
  'exit /b 1',
  '',
].join('\r\n');

export async function writeFakeManagerWindows(bin: string, name: string): Promise<void> {
  await fs.writeFile(path.join(bin, `${name}.cmd`), SCRIPT);
}
