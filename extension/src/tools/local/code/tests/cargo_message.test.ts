import * as path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseCargoOutput } from '../cargo_message';
import type { CargoPackage } from '../cargo_metadata';

const cargoPackage = (id: string, name: string, root: string, workspaceMember: boolean): CargoPackage => ({
  id,
  name,
  root,
  manifestPath: path.join(root, 'Cargo.toml'),
  workspaceMember,
});

const compilerMessage = (packageId: string, fileName: string, message: string, level = 'error') =>
  JSON.stringify({
    reason: 'compiler-message',
    package_id: packageId,
    message: {
      message,
      level,
      code: { code: 'E0001' },
      spans: [
        {
          file_name: fileName,
          line_start: 7,
          column_start: 11,
          is_primary: true,
        },
      ],
    },
  });

describe('parseCargoOutput', () => {
  it('resolves a diagnostic relative to the package that emitted it', () => {
    const workspace = path.resolve('/workspace');
    const app = cargoPackage('app 0.1.0', 'app', path.join(workspace, 'app'), true);
    const library = cargoPackage('library 0.1.0', 'library', path.resolve('/shared/library'), false);

    const parsed = parseCargoOutput(
      compilerMessage(library.id, 'src/lib.rs', 'broken dependency'),
      [app, library],
      app.root,
    );

    expect(parsed.diagnostics).toEqual([
      {
        path: path.join(library.root, 'src', 'lib.rs'),
        line: 7,
        column: 11,
        severity: 'error',
        message: 'broken dependency',
        code: 'E0001',
      },
    ]);
  });

  it('resolves workspace-relative Cargo paths without duplicating the package directory', () => {
    const workspace = path.resolve('/workspace');
    const second = cargoPackage('second 0.1.0', 'second', path.join(workspace, 'second'), true);

    const parsed = parseCargoOutput(
      compilerMessage(second.id, 'second/src/lib.rs', 'second error'),
      [second],
      second.root,
      workspace,
    );

    expect(parsed.diagnostics[0]?.path).toBe(path.join(second.root, 'src', 'lib.rs'));
  });

  it('does not confuse identical relative paths from different workspace packages', () => {
    const workspace = path.resolve('/workspace');
    const first = cargoPackage('first 0.1.0', 'first', path.join(workspace, 'first'), true);
    const second = cargoPackage('second 0.1.0', 'second', path.join(workspace, 'second'), true);

    const parsed = parseCargoOutput(
      [
        compilerMessage(first.id, 'src/lib.rs', 'first error'),
        compilerMessage(second.id, 'src/lib.rs', 'second error'),
      ].join('\n'),
      [first, second],
      workspace,
    );

    expect(parsed.diagnostics.map((diagnostic) => diagnostic.path)).toEqual([
      path.join(first.root, 'src', 'lib.rs'),
      path.join(second.root, 'src', 'lib.rs'),
    ]);
  });

  it('prefers primary spans and preserves successful build completion', () => {
    const root = path.resolve('/workspace/app');
    const app = cargoPackage('app 0.1.0', 'app', root, true);

    const output = [
      JSON.stringify({
        reason: 'compiler-message',
        package_id: app.id,
        message: {
          message: 'warning',
          level: 'warning',
          spans: [
            {
              file_name: 'src/secondary.rs',
              line_start: 1,
              column_start: 1,
              is_primary: false,
            },
            {
              file_name: 'src/main.rs',
              line_start: 2,
              column_start: 3,
              is_primary: true,
            },
          ],
        },
      }),
      JSON.stringify({ reason: 'build-finished', success: true }),
    ].join('\n');

    const parsed = parseCargoOutput(output, [app], root);

    expect(parsed).toMatchObject({
      buildFinished: true,
      buildSucceeded: true,
    });
    expect(parsed.diagnostics).toHaveLength(1);
    expect(parsed.diagnostics[0]).toMatchObject({
      path: path.join(root, 'src', 'main.rs'),
      line: 2,
      column: 3,
      severity: 'warning',
    });
  });

  it('falls back to the checked package root when Cargo reports an unknown package id', () => {
    const root = path.resolve('/workspace/app');

    const parsed = parseCargoOutput(compilerMessage('unknown package', 'src/main.rs', 'error'), [], root);

    expect(parsed.diagnostics[0]?.path).toBe(path.join(root, 'src', 'main.rs'));
  });

  it('records an unsuccessful build even when Cargo emits no compiler diagnostic', () => {
    const parsed = parseCargoOutput(
      JSON.stringify({ reason: 'build-finished', success: false }),
      [],
      path.resolve('/workspace'),
    );

    expect(parsed).toEqual({
      diagnostics: [],
      buildFinished: true,
      buildSucceeded: false,
    });
  });
});
