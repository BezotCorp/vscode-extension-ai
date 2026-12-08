import * as path from 'node:path';

import type { CodeDiagnostic } from './check_code_types';

const TYPESCRIPT_DIAGNOSTIC = /^(.*)\((\d+),(\d+)\):\s+error\s+(TS\d+):\s+(.+)$/;

export function parseNodeDiagnostics(output: string, packageRoot: string): CodeDiagnostic[] {
  const diagnostics: CodeDiagnostic[] = [];

  for (const line of output.split(/\r?\n/)) {
    const match = TYPESCRIPT_DIAGNOSTIC.exec(line.trim());

    if (!match) {
      continue;
    }

    diagnostics.push({
      path: path.isAbsolute(match[1]) ? path.normalize(match[1]) : path.normalize(path.resolve(packageRoot, match[1])),
      line: Number(match[2]),
      column: Number(match[3]),
      severity: 'error',
      code: match[4],
      message: match[5],
    });
  }

  return diagnostics;
}
