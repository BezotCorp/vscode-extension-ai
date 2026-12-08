import * as fs from 'node:fs/promises';
import * as path from 'node:path';

// Also used on macOS. It is called as `<manager> run <script>`.
const SCRIPT = `#!/bin/sh
case "$*" in
  *"run check"*|*"run typecheck"*|*"run type-check"*|*"run compile"*)
    if [ -f "$PWD/check-fails" ]; then
      printf '%s\n' 'src/index.ts(1,7): error TS2322: Type string is not assignable to type number.'
      exit 2
    fi
    exit 0
    ;;
  *"run test"*)
    if [ -f "$PWD/test-fails" ]; then
      printf '%s\n' 'tests failed'
      exit 1
    fi
    exit 0
    ;;
esac
exit 9
`;

export async function writeFakeManagerLinux(bin: string, name: string): Promise<void> {
  await fs.writeFile(path.join(bin, name), SCRIPT, { mode: 0o755 });
}
