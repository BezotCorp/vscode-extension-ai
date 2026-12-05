import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../tests/support/fake_vscode')).fakeVscode);

import { openFolder } from '../../../tests/support/fake_vscode';
import type { ToolAccessGuard } from '../../../tool_access_guard';
import type { ToolExecutionResult } from '../../../tool_execution_result';
import { CheckCodeTool } from '../check_code_tool';
import { TestCodeTool } from '../test_code_tool';

const guard = {
  authorize: vi.fn(async (..._args: unknown[]) => undefined),
};

const asGuard = () => guard as unknown as ToolAccessGuard;

let base: string;

const write = async (target: string, content: string) => {
  await fs.mkdir(path.dirname(target), { recursive: true });
  await fs.writeFile(target, content);
};

const details = (result: ToolExecutionResult) => (result.details?.results ?? []) as Array<Record<string, unknown>>;

async function createFakeManager(name: 'npm' | 'pnpm') {
  const bin = path.join(base, 'bin');
  await fs.mkdir(bin, { recursive: true });

  const executable = path.join(bin, name);

  await write(
    executable,
    `#!/bin/sh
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
`,
  );

  await fs.chmod(executable, 0o755);
  return bin;
}

describe('Node semantic code tools', () => {
  const originalPath = process.env.PATH;

  beforeEach(async () => {
    base = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'bezotcorp-node-code-')));
    guard.authorize.mockClear();
  });

  afterEach(async () => {
    process.env.PATH = originalPath;
    await fs.rm(base, { recursive: true, force: true });
  });

  it('uses pnpm workspace ownership for a package without packageManager', async () => {
    const workspace = path.join(base, 'workspace');
    const app = path.join(workspace, 'app');
    const bin = await createFakeManager('pnpm');

    process.env.PATH = `${bin}${path.delimiter}${originalPath ?? ''}`;

    await write(path.join(workspace, 'pnpm-workspace.yaml'), 'packages:\n  - app\n');
    await write(path.join(workspace, 'pnpm-lock.yaml'), "lockfileVersion: '9.0'\n");
    await write(
      path.join(app, 'package.json'),
      JSON.stringify({
        name: 'app',
        scripts: {
          compile: 'tsc -p ./',
          test: 'vitest run',
        },
      }),
    );
    await write(path.join(app, 'src', 'index.ts'), 'export const value = 42;\n');

    openFolder(workspace);

    const checked = await new CheckCodeTool(asGuard()).execute({
      paths: ['app/src/index.ts'],
    });
    const tested = await new TestCodeTool(asGuard()).execute({
      paths: ['app/src/index.ts'],
    });

    expect(checked.status).toBe('success');
    expect(details(checked)[0]).toMatchObject({
      status: 'valid',
      path: path.join(app, 'src', 'index.ts'),
    });
    expect(tested.status).toBe('success');
    expect(details(tested)[0]).toMatchObject({
      status: 'passed',
      executionScope: 'app',
    });
  });

  it('uses npm when package-lock.json owns the package', async () => {
    const app = path.join(base, 'app');
    const bin = await createFakeManager('npm');

    process.env.PATH = `${bin}${path.delimiter}${originalPath ?? ''}`;

    await write(path.join(app, 'package-lock.json'), '{}\n');
    await write(
      path.join(app, 'package.json'),
      JSON.stringify({
        name: 'npm-app',
        scripts: {
          typecheck: 'tsc --noEmit',
          test: 'vitest run',
        },
      }),
    );
    await write(path.join(app, 'src', 'index.ts'), 'export const value = 42;\n');

    openFolder(app);

    const checked = await new CheckCodeTool(asGuard()).execute({
      paths: ['src/index.ts'],
    });
    const tested = await new TestCodeTool(asGuard()).execute({
      paths: ['src/index.ts'],
    });

    expect(checked.status).toBe('success');
    expect(details(checked)[0]?.status).toBe('valid');
    expect(tested.status).toBe('success');
    expect(details(tested)[0]?.status).toBe('passed');
  });

  it('attributes TypeScript diagnostics to the requested Node file', async () => {
    const app = path.join(base, 'app');
    const bin = await createFakeManager('npm');

    process.env.PATH = `${bin}${path.delimiter}${originalPath ?? ''}`;

    await write(path.join(app, 'package-lock.json'), '{}\n');
    await write(
      path.join(app, 'package.json'),
      JSON.stringify({
        name: 'npm-app',
        scripts: { check: 'tsc --noEmit' },
      }),
    );
    await write(path.join(app, 'src', 'index.ts'), 'export const value = 42;\n');
    await write(path.join(app, 'check-fails'), '');

    openFolder(app);

    const result = await new CheckCodeTool(asGuard()).execute({
      paths: ['src/index.ts'],
    });

    expect(result.status).toBe('success');
    expect(details(result)[0]).toMatchObject({
      status: 'invalid',
      diagnostics: [
        {
          path: path.join(app, 'src', 'index.ts'),
          severity: 'error',
          code: 'TS2322',
        },
      ],
    });
  });

  it('does not claim a clean Node file is valid when package validation fails elsewhere', async () => {
    const app = path.join(base, 'app');
    const bin = await createFakeManager('npm');

    process.env.PATH = `${bin}${path.delimiter}${originalPath ?? ''}`;

    await write(path.join(app, 'package-lock.json'), '{}\n');
    await write(
      path.join(app, 'package.json'),
      JSON.stringify({
        name: 'npm-app',
        scripts: { check: 'tsc --noEmit' },
      }),
    );
    await write(path.join(app, 'src', 'clean.ts'), 'export const clean = 1;\n');
    await write(path.join(app, 'check-fails'), '');

    openFolder(app);

    const result = await new CheckCodeTool(asGuard()).execute({
      paths: ['src/clean.ts'],
    });

    expect(result.status).toBe('success');
    expect(details(result)[0]).toMatchObject({
      status: 'indeterminate',
      diagnostics: [],
      suggestedScope: '.',
    });
  });

  it('reports a failing Node package test without attributing it to a source file', async () => {
    const app = path.join(base, 'app');
    const bin = await createFakeManager('npm');

    process.env.PATH = `${bin}${path.delimiter}${originalPath ?? ''}`;

    await write(path.join(app, 'package-lock.json'), '{}\n');
    await write(
      path.join(app, 'package.json'),
      JSON.stringify({
        name: 'npm-app',
        scripts: { test: 'vitest run' },
      }),
    );
    await write(path.join(app, 'src', 'index.ts'), 'export const value = 42;\n');
    await write(path.join(app, 'test-fails'), '');

    openFolder(app);

    const result = await new TestCodeTool(asGuard()).execute({
      paths: ['src/index.ts'],
    });

    expect(result.status).toBe('success');
    expect(details(result)[0]).toMatchObject({
      status: 'failed',
      executionScope: '.',
      failedTests: [
        {
          name: 'test script',
          output: expect.stringContaining('tests failed'),
        },
      ],
    });
    expect(String(details(result)[0]?.message)).toContain('not falsely attributed');
  });

  it('refuses Node validation when no semantic validation script is declared', async () => {
    const app = path.join(base, 'app');

    await write(path.join(app, 'package-lock.json'), '{}\n');
    await write(
      path.join(app, 'package.json'),
      JSON.stringify({
        name: 'npm-app',
        scripts: { build: 'vite build' },
      }),
    );
    await write(path.join(app, 'src', 'index.ts'), 'export const value = 42;\n');

    openFolder(app);

    const result = await new CheckCodeTool(asGuard()).execute({
      paths: ['src/index.ts'],
    });

    expect(result).toMatchObject({
      status: 'error',
      reason: 'project_detection_failed',
      executed: false,
    });
    expect(result.message).toContain('does not declare a supported code-validation script');
    expect(guard.authorize).not.toHaveBeenCalled();
  });

  it('does not inherit package-manager signals from outside the current workspace', async () => {
    const outer = path.join(base, 'outer');
    const app = path.join(outer, 'app');
    const bin = await createFakeManager('pnpm');

    process.env.PATH = `${bin}${path.delimiter}${originalPath ?? ''}`;

    await write(path.join(outer, 'pnpm-lock.yaml'), "lockfileVersion: '9.0'\n");
    await write(
      path.join(app, 'package.json'),
      JSON.stringify({
        name: 'bounded-app',
        scripts: { check: 'tsc --noEmit' },
      }),
    );
    await write(path.join(app, 'src', 'index.ts'), 'export const value = 42;\n');

    openFolder(app);

    const result = await new CheckCodeTool(asGuard()).execute({
      paths: ['src/index.ts'],
    });

    expect(result).toMatchObject({
      status: 'error',
      reason: 'project_detection_failed',
      executed: false,
    });
    expect(result.message).toContain('package manager cannot be determined inside the current workspace');
    expect(guard.authorize).not.toHaveBeenCalled();
  });

  it('prefers a package-manager signal inside the current workspace over outer signals', async () => {
    const outer = path.join(base, 'outer');
    const app = path.join(outer, 'app');
    const bin = await createFakeManager('npm');

    process.env.PATH = `${bin}${path.delimiter}${originalPath ?? ''}`;

    await write(path.join(outer, 'pnpm-lock.yaml'), "lockfileVersion: '9.0'\n");
    await write(path.join(app, 'package-lock.json'), '{}\n');
    await write(
      path.join(app, 'package.json'),
      JSON.stringify({
        name: 'bounded-npm-app',
        scripts: { check: 'tsc --noEmit' },
      }),
    );
    await write(path.join(app, 'src', 'index.ts'), 'export const value = 42;\n');

    openFolder(app);

    const result = await new CheckCodeTool(asGuard()).execute({
      paths: ['src/index.ts'],
    });

    expect(result.status).toBe('success');
    expect(details(result)[0]?.status).toBe('valid');
  });

  it('supports Rust and Node paths in the same semantic check request', async () => {
    const workspace = path.join(base, 'workspace');
    const rust = path.join(workspace, 'rust');
    const node = path.join(workspace, 'node');
    const bin = await createFakeManager('npm');

    process.env.PATH = `${bin}${path.delimiter}${originalPath ?? ''}`;

    await write(
      path.join(rust, 'Cargo.toml'),
      `[package]
name = "hybrid-rust"
version = "0.1.0"
edition = "2024"
`,
    );
    await write(path.join(rust, 'src', 'lib.rs'), 'pub fn value() -> u32 { 42 }\n');

    await write(path.join(node, 'package-lock.json'), '{}\n');
    await write(
      path.join(node, 'package.json'),
      JSON.stringify({
        name: 'hybrid-node',
        scripts: { check: 'tsc --noEmit' },
      }),
    );
    await write(path.join(node, 'src', 'index.ts'), 'export const value = 42;\n');

    openFolder(workspace);

    const result = await new CheckCodeTool(asGuard()).execute({
      paths: ['rust/src/lib.rs', 'node/src/index.ts'],
    });

    expect(result.status).toBe('success');
    expect(details(result).map((entry) => entry.status)).toEqual(['valid', 'valid']);
    expect(guard.authorize).toHaveBeenCalledTimes(2);
  });
});
