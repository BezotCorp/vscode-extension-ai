import { execFileSync } from 'node:child_process';
import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../../support/fake_vscode')).fakeVscode);

import { InstallRepositoryHooksTool } from '../../../../../src/tools/local/git/install_repository_hooks_tool';
import type { SecurityService } from '../../../../../src/tools/security_service';
import { openFolder } from '../../../../support/fake_vscode';

const guard = {
  assertAvailable: vi.fn(),
  authorize: vi.fn(async (..._args: unknown[]) => ({ revalidate: async () => undefined })),
};

const asGuard = () => guard as unknown as SecurityService;

let base: string;
let repo: string;

const git = (...args: string[]) =>
  execFileSync('git', args, {
    cwd: repo,
    encoding: 'utf8',
    env: {
      ...process.env,
      GIT_CONFIG_GLOBAL: path.join(base, 'git-config'),
      GIT_CONFIG_NOSYSTEM: '1',
    },
  });

describe('InstallRepositoryHooksTool', () => {
  beforeEach(async () => {
    base = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'bezotcorp-install-hooks-')));
    repo = path.join(base, 'repo');

    await fs.mkdir(repo);
    git('init', '-q');

    openFolder(repo);
    guard.authorize.mockClear();
  });

  afterEach(async () => {
    await fs.rm(base, { recursive: true, force: true });
  });

  it('uses the permission convention required for repository-controlled execution', () => {
    const tool = new InstallRepositoryHooksTool(asGuard());

    expect(tool).toMatchObject({
      permissionDefault: 'ask',
      requiresTrust: true,
      readOnlyCompatible: false,
    });
  });

  it('installs repository hooks through the repository-provided installer and verifies them', async () => {
    await createInstaller(`#!/bin/sh
set -eu
git config --local core.hooksPath .githooks
printf 'installed\\n'
`);

    const result = await new InstallRepositoryHooksTool(asGuard()).execute({});

    expect(result).toMatchObject({
      status: 'success',
      executed: true,
      retryable: false,
      details: { active: true },
    });
    expect(result.message).toBe('Repository hooks were installed and verified as active.');
    expect(result.content).toContain('installed');
    expect(git('config', '--local', '--get', 'core.hooksPath').trim()).toBe('.githooks');

    expect(guard.authorize).toHaveBeenCalledOnce();

    const authorization = guard.authorize.mock.calls[0]?.[0] as {
      action: string;
      detail?: string;
      resources: { path: string; isDirectory: boolean }[];
    };

    expect(authorization.action).toBe(`install the repository hooks in ${repo}`);
    expect(authorization.detail).toContain('repository-provided hook installer');
    expect(authorization.resources).toMatchObject([
      {
        path: repo,
        isDirectory: true,
      },
      { path: path.join(repo, '.githooks', 'install'), isDirectory: false },
    ]);
  });

  it('does not ask permission or run the installer when hooks are already active', async () => {
    await createInstaller(`#!/bin/sh
exit 99
`);
    git('config', '--local', 'core.hooksPath', '.githooks');

    const result = await new InstallRepositoryHooksTool(asGuard()).execute({});

    expect(result).toMatchObject({
      status: 'success',
      executed: true,
      message: 'Repository hooks are already active.',
      details: { active: true },
    });
    expect(guard.authorize).not.toHaveBeenCalled();
  });

  it('refuses installation when the repository declares no installer', async () => {
    const result = await new InstallRepositoryHooksTool(asGuard()).execute({});

    expect(result).toMatchObject({
      status: 'error',
      reason: 'hooks_not_declared',
      executed: false,
      retryable: false,
    });
    expect(guard.authorize).not.toHaveBeenCalled();
  });

  it('does not claim success when the installer exits successfully without activating hooks', async () => {
    await createInstaller(`#!/bin/sh
set -eu
printf 'did nothing\\n'
`);

    const result = await new InstallRepositoryHooksTool(asGuard()).execute({});

    expect(result).toMatchObject({
      status: 'error',
      reason: 'installation_not_effective',
      executed: true,
      retryable: false,
    });
    expect(result.message).toContain('still not active');
    expect(result.content).toContain('did nothing');
    expect(guard.authorize).toHaveBeenCalledOnce();
  });

  it('reports an installer failure without pretending the hooks are active', async () => {
    await createInstaller(`#!/bin/sh
printf 'installation failed\\n' >&2
exit 7
`);

    const result = await new InstallRepositoryHooksTool(asGuard()).execute({});

    expect(result).toMatchObject({
      status: 'error',
      reason: 'installer_failed',
      executed: true,
      retryable: false,
    });
    expect(result.message).toContain('code 7');
    expect(result.content).toContain('installation failed');

    expect(() => git('config', '--local', '--get', 'core.hooksPath')).toThrow();
  });
});

async function createInstaller(content: string): Promise<void> {
  const directory = path.join(repo, '.githooks');
  const installer = path.join(directory, 'install');

  await fs.mkdir(directory, { recursive: true });
  await fs.writeFile(installer, content);
  await fs.chmod(installer, 0o755);
}
