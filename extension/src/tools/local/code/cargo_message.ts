import * as path from 'node:path';

import type { CargoPackage } from './cargo_metadata';
import type { CodeDiagnostic } from './check_code_types';

type CargoSpan = {
  file_name?: unknown;
  line_start?: unknown;
  column_start?: unknown;
  is_primary?: unknown;
};

type CargoDiagnosticCode = {
  code?: unknown;
};

type CargoCompilerMessage = {
  reason?: unknown;
  package_id?: unknown;
  message?: {
    message?: unknown;
    level?: unknown;
    code?: CargoDiagnosticCode | null;
    spans?: CargoSpan[];
  };
};

export type ParsedCargoOutput = {
  diagnostics: CodeDiagnostic[];
  buildFinished: boolean;
  buildSucceeded?: boolean;
};

export function parseCargoOutput(
  stdout: string,
  localPackages: CargoPackage[],
  fallbackRoot: string,
  workspaceRoot = fallbackRoot,
): ParsedCargoOutput {
  const diagnostics: CodeDiagnostic[] = [];
  const packageRoots = new Map(localPackages.map((cargoPackage) => [cargoPackage.id, cargoPackage.root]));
  let buildFinished = false;
  let buildSucceeded: boolean | undefined;

  for (const line of stdout.split('\n')) {
    if (!line.trim()) {
      continue;
    }

    let value: CargoCompilerMessage & { success?: unknown };

    try {
      value = JSON.parse(line) as CargoCompilerMessage & { success?: unknown };
    } catch {
      continue;
    }

    if (value.reason === 'build-finished') {
      buildFinished = true;

      if (typeof value.success === 'boolean') {
        buildSucceeded = value.success;
      }

      continue;
    }

    if (value.reason !== 'compiler-message' || !value.message) {
      continue;
    }

    const message = value.message;
    const spans = Array.isArray(message.spans) ? message.spans : [];
    const primarySpans = spans.filter((span) => span.is_primary === true && typeof span.file_name === 'string');
    const selectedSpans =
      primarySpans.length > 0 ? primarySpans : spans.filter((span) => typeof span.file_name === 'string');

    const packageRoot =
      typeof value.package_id === 'string' ? (packageRoots.get(value.package_id) ?? fallbackRoot) : fallbackRoot;

    for (const span of selectedSpans) {
      const fileName = span.file_name as string;

      diagnostics.push({
        path: resolveDiagnosticPath(packageRoot, workspaceRoot, fileName),
        ...(typeof span.line_start === 'number' ? { line: span.line_start } : {}),
        ...(typeof span.column_start === 'number' ? { column: span.column_start } : {}),
        severity: typeof message.level === 'string' ? message.level : 'unknown',
        message: typeof message.message === 'string' ? message.message : 'Compiler diagnostic.',
        ...(typeof message.code?.code === 'string' ? { code: message.code.code } : {}),
      });
    }
  }

  return {
    diagnostics,
    buildFinished,
    buildSucceeded,
  };
}

function resolveDiagnosticPath(packageRoot: string, workspaceRoot: string, fileName: string): string {
  if (path.isAbsolute(fileName)) {
    return path.normalize(fileName);
  }

  const workspacePath = path.resolve(workspaceRoot, fileName);

  if (containsPath(packageRoot, workspacePath)) {
    return path.normalize(workspacePath);
  }

  return path.normalize(path.resolve(packageRoot, fileName));
}

function containsPath(parent: string, child: string): boolean {
  const relative = path.relative(path.normalize(parent), path.normalize(child));

  return (
    relative === '' || (!(relative === '..' || relative.startsWith(`..${path.sep}`)) && !path.isAbsolute(relative))
  );
}
