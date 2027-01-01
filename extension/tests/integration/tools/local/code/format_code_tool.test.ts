import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../../support/fake_vscode')).fakeVscode);

import { FormatCodeTool } from '../../../../../src/tools/local/code/format_code_tool';
import type { SecurityService } from '../../../../../src/tools/security_service';
import { openFolder } from '../../../../support/fake_vscode';

const guard = {
  assertAvailable: vi.fn(),
  authorize: vi.fn(async (..._args: unknown[]) => ({ revalidate: async () => undefined })),
};

const asGuard = () => guard as unknown as SecurityService;

let root: string;

async function write(target: string, content: string): Promise<void> {
  await fs.mkdir(path.dirname(target), { recursive: true });
  await fs.writeFile(target, content);
}

async function git(...args: string[]): Promise<void> {
  const { spawn } = await import('node:child_process');

  await new Promise<void>((resolve, reject) => {
    const child = spawn('git', args, { cwd: root, stdio: 'ignore' });

    child.on('error', reject);
    child.on('close', (code) => (code === 0 ? resolve() : reject(new Error(`git exited ${code}`))));
  });
}

async function declareFormattingHook(active: boolean, installer = true): Promise<void> {
  const hooks = path.join(root, '.githooks');

  await fs.mkdir(hooks, { recursive: true });
  await write(path.join(hooks, 'pre-commit'), '#!/bin/sh\nstandardizer fix\n');

  if (installer) {
    await write(path.join(hooks, 'install'), '#!/bin/sh\n');
  }

  if (active) {
    await git('config', '--local', 'core.hooksPath', '.githooks');
  }
}

describe('format_code', () => {
  beforeEach(async () => {
    root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'bezotcorp-format-code-')));
    openFolder(root);
    await git('init');
    guard.authorize.mockClear();
  });

  afterEach(async () => {
    await fs.rm(root, { recursive: true, force: true });
  });

  it('refuses paths of several repositories when one manages its own formatting', async () => {
    await write(path.join(root, 'src', 'lib.rs'), 'pub fn value() {}\n');
    await write(path.join(root, 'nested', 'src', 'lib.rs'), 'pub fn value() {}\n');
    await fs.mkdir(path.join(root, 'nested', '.git'));
    await declareFormattingHook(true);

    const result = await new FormatCodeTool(asGuard()).execute({ paths: ['src/lib.rs', 'nested/src/lib.rs'] });

    expect(result).toMatchObject({ status: 'error', executed: false });
    expect(JSON.stringify(result)).toContain('mixed_repositories');
    expect(guard.authorize).not.toHaveBeenCalled();
  });

  it('defers repository-managed formatting to an active pre-commit hook without executing it', async () => {
    await write(path.join(root, 'src', 'lib.rs'), 'pub fn value()->u32{42}\n');
    await declareFormattingHook(true);

    const result = await new FormatCodeTool(asGuard()).execute({
      paths: ['src/lib.rs'],
    });

    expect(result).toMatchObject({
      status: 'success',
      executed: false,
      retryable: false,
      details: {
        status: 'deferred_to_hook',
        trigger: 'pre-commit',
        hooksActive: true,
      },
    });
    expect(result.message).toContain('Do not force or duplicate');
    expect(result.message).toContain('does not mean a commit should be created');
    expect(guard.authorize).not.toHaveBeenCalled();
  });

  it('asks the AI to use repository hook activation when formatting automation exists but is inactive', async () => {
    await write(path.join(root, 'src', 'lib.rs'), 'pub fn value()->u32{42}\n');
    await declareFormattingHook(false);

    const result = await new FormatCodeTool(asGuard()).execute({
      paths: ['src/lib.rs'],
    });

    expect(result).toMatchObject({
      status: 'success',
      executed: false,
      retryable: true,
      details: {
        status: 'repository_hooks_inactive',
        trigger: 'pre-commit',
        hooksActive: false,
        installationAvailable: true,
      },
    });
    expect(result.message).toContain('install_repository_hooks');
    expect(result.message).toContain('Do not bypass');
    expect(guard.authorize).not.toHaveBeenCalled();
  });

  it('does not invent hook activation when the repository has no installer', async () => {
    await write(path.join(root, 'src', 'lib.rs'), 'pub fn value()->u32{42}\n');
    await declareFormattingHook(false, false);

    const result = await new FormatCodeTool(asGuard()).execute({
      paths: ['src/lib.rs'],
    });

    expect(result).toMatchObject({
      status: 'success',
      executed: false,
      details: {
        status: 'repository_hooks_inactive',
        installationAvailable: false,
      },
    });
    expect(result.message).not.toContain('Use install_repository_hooks');
    expect(guard.authorize).not.toHaveBeenCalled();
  });

  it('validates requested paths even when formatting is delegated to hooks', async () => {
    await declareFormattingHook(true);

    const result = await new FormatCodeTool(asGuard()).execute({
      paths: ['missing.rs'],
    });

    expect(result).toMatchObject({
      status: 'error',
      reason: 'invalid_path',
      executed: false,
    });
    expect(guard.authorize).not.toHaveBeenCalled();
  });

  it('refuses Node formatting when no repository automation or declared formatting script exists', async () => {
    await write(path.join(root, 'package-lock.json'), '{}\n');
    await write(
      path.join(root, 'package.json'),
      JSON.stringify({
        name: 'app',
        scripts: {
          check: 'tsc --noEmit',
        },
      }),
    );
    await write(path.join(root, 'src', 'index.ts'), 'export const value=42;\n');

    const result = await new FormatCodeTool(asGuard()).execute({
      paths: ['src/index.ts'],
    });

    expect(result).toMatchObject({
      status: 'error',
      reason: 'formatter_not_found',
      executed: false,
    });
    expect(result.message).toContain('does not declare a supported formatting script');
    expect(guard.authorize).not.toHaveBeenCalled();
  });

  it('gives repository-managed formatting priority over a Node formatting script', async () => {
    await write(path.join(root, 'package-lock.json'), '{}\n');
    await write(
      path.join(root, 'package.json'),
      JSON.stringify({
        name: 'app',
        scripts: {
          format: 'biome format --write .',
        },
      }),
    );
    await write(path.join(root, 'src', 'index.ts'), 'export const value=42;\n');
    await declareFormattingHook(true);

    const result = await new FormatCodeTool(asGuard()).execute({
      paths: ['src/index.ts'],
    });

    expect(result).toMatchObject({
      status: 'success',
      executed: false,
      details: {
        status: 'deferred_to_hook',
      },
    });
    expect(guard.authorize).not.toHaveBeenCalled();
  });
});
