import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../tests/support/fake_vscode')).fakeVscode);

import { openFolder } from '../../../tests/support/fake_vscode';
import type { ToolAccessGuard } from '../../../tool_access_guard';
import type { ToolExecutionResult } from '../../../tool_execution_result';
import { CheckCodeTool } from '../check_code_tool';

const guard = {
  authorize: vi.fn(async (..._args: unknown[]) => undefined),
};

const asGuard = () => guard as unknown as ToolAccessGuard;

type CheckResult = {
  path: string;
  status: 'valid' | 'invalid' | 'indeterminate';
  diagnostics: {
    path: string;
    severity: string;
    message: string;
  }[];
  message?: string;
  suggestedScope?: string;
};

let base: string;
let app: string;

const write = async (target: string, content: string) => {
  await fs.mkdir(path.dirname(target), { recursive: true });
  await fs.writeFile(target, content);
};

const results = (result: ToolExecutionResult): CheckResult[] => (result.details?.results ?? []) as CheckResult[];

const createPackage = async (root: string, name: string, source: string, dependencies = '') => {
  await write(
    path.join(root, 'Cargo.toml'),
    `[package]
name = "${name}"
version = "0.1.0"
edition = "2024"

${dependencies}`,
  );
  await write(path.join(root, 'src', 'lib.rs'), source);
};

describe('CheckCodeTool', () => {
  beforeEach(async () => {
    base = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'bezotcorp-check-code-')));
    app = path.join(base, 'app');

    await createPackage(app, 'check-code-app', 'pub fn value() -> u32 { 42 }\n');
    openFolder(app);
    guard.authorize.mockClear();
  });

  afterEach(async () => {
    await fs.rm(base, { recursive: true, force: true });
  });

  it('follows the tool permission convention for project-controlled execution', () => {
    const tool = new CheckCodeTool(asGuard());

    expect(tool).toMatchObject({
      permissionDefault: 'ask',
      requiresTrust: true,
      readOnlyCompatible: false,
    });
  });

  it('declares a requested Rust file valid only after Cargo successfully validates its package', async () => {
    const result = await new CheckCodeTool(asGuard()).execute({ paths: ['src/lib.rs'] });

    expect(result.status).toBe('success');
    expect(results(result)).toMatchObject([
      {
        path: path.join(app, 'src', 'lib.rs'),
        status: 'valid',
        diagnostics: [],
      },
    ]);
    expect(guard.authorize).toHaveBeenCalledOnce();
  });

  it('reports an error in the requested file as invalid', async () => {
    await write(path.join(app, 'src', 'lib.rs'), 'pub fn value() -> u32 { "not a number" }\n');

    const result = await new CheckCodeTool(asGuard()).execute({ paths: ['src/lib.rs'] });
    const checked = results(result)[0];

    expect(result.status).toBe('success');
    expect(checked?.status).toBe('invalid');
    expect(checked?.diagnostics.some((diagnostic) => diagnostic.severity === 'error')).toBe(true);
    expect(checked?.diagnostics[0]?.path).toBe(path.join(app, 'src', 'lib.rs'));
  });

  it('does not call a clean requested file valid when another file blocks package validation', async () => {
    await write(path.join(app, 'src', 'broken.rs'), 'pub fn broken() -> u32 { "wrong" }\n');
    await write(path.join(app, 'src', 'lib.rs'), 'mod broken;\npub fn value() -> u32 { 42 }\n');

    const result = await new CheckCodeTool(asGuard()).execute({ paths: ['src/lib.rs'] });
    const checked = results(result)[0];

    expect(result.status).toBe('success');
    expect(checked).toMatchObject({
      path: path.join(app, 'src', 'lib.rs'),
      status: 'indeterminate',
      diagnostics: [],
    });
    expect(checked?.message).toContain('validation is blocked');
    expect(checked?.suggestedScope).toBe('src/broken.rs');
  });

  it('identifies a broken local path dependency outside the workspace as the blocker', async () => {
    const dependency = path.join(base, 'shared-library');

    await createPackage(dependency, 'shared-library', 'pub fn dependency_value() -> u32 { "wrong" }\n');

    await createPackage(
      app,
      'check-code-app',
      'pub fn value() -> u32 { shared_library::dependency_value() }\n',
      `[dependencies]
shared-library = { path = "../shared-library" }
`,
    );

    const result = await new CheckCodeTool(asGuard()).execute({ paths: ['src/lib.rs'] });
    const checked = results(result)[0];

    expect(result.status).toBe('success');
    expect(checked).toMatchObject({
      path: path.join(app, 'src', 'lib.rs'),
      status: 'indeterminate',
      diagnostics: [],
    });
    expect(checked?.message).toContain('local package "shared-library"');
    expect(checked?.suggestedScope).toBe(path.join(dependency, 'src', 'lib.rs').replaceAll(path.sep, '/'));
  });

  it('keeps diagnostics of workspace packages with identical relative paths separate', async () => {
    const workspace = path.join(base, 'workspace');
    const first = path.join(workspace, 'first');
    const second = path.join(workspace, 'second');

    await write(
      path.join(workspace, 'Cargo.toml'),
      `[workspace]
members = ["first", "second"]
resolver = "3"
`,
    );
    await createPackage(first, 'first', 'pub fn first() -> u32 { 1 }\n');
    await createPackage(second, 'second', 'pub fn second() -> u32 { "wrong" }\n');

    openFolder(workspace);

    const valid = await new CheckCodeTool(asGuard()).execute({
      paths: ['first/src/lib.rs'],
    });

    expect(results(valid)).toMatchObject([
      {
        path: path.join(first, 'src', 'lib.rs'),
        status: 'valid',
        diagnostics: [],
      },
    ]);

    guard.authorize.mockClear();

    const invalid = await new CheckCodeTool(asGuard()).execute({
      paths: ['second/src/lib.rs'],
    });
    const checked = results(invalid)[0];

    expect(checked?.status).toBe('invalid');
    expect(checked?.diagnostics[0]?.path).toBe(path.join(second, 'src', 'lib.rs'));
  });

  it('groups multiple requested paths from the same package into one Cargo validation', async () => {
    await write(path.join(app, 'src', 'other.rs'), 'pub fn other() -> u32 { 7 }\n');
    await write(path.join(app, 'src', 'lib.rs'), 'mod other;\npub fn value() -> u32 { other::other() }\n');

    const result = await new CheckCodeTool(asGuard()).execute({
      paths: ['src/lib.rs', 'src/other.rs'],
    });

    expect(result.status).toBe('success');
    expect(results(result).map((entry) => entry.status)).toEqual(['valid', 'valid']);
    expect(guard.authorize).toHaveBeenCalledOnce();
  });

  it('rejects unsupported files before asking permission or running Cargo validation', async () => {
    await write(path.join(app, 'README.md'), '# test\n');

    const result = await new CheckCodeTool(asGuard()).execute({
      paths: ['README.md'],
    });

    expect(result).toMatchObject({
      status: 'error',
      reason: 'project_detection_failed',
      executed: false,
    });
    expect(result.message).toContain('not a supported Rust or Node source file');
    expect(guard.authorize).not.toHaveBeenCalled();
  });
});
