import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../tools/tests/support/fake_vscode')).fakeVscode);

import { openFolder } from '../../tools/tests/support/fake_vscode';
import { collectRepositoryContext } from '../repository_guidance';

let root: string;

describe('repository guidance', () => {
  beforeEach(async () => {
    root = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'bezotcorp-repository-guidance-')));
    openFolder(root);
    await git('init');
  });

  afterEach(async () => {
    await fs.rm(root, { recursive: true, force: true });
  });

  it('does not invent hook guidance when the repository declares no hooks', async () => {
    expect(await collectRepositoryContext()).toEqual({ root });
  });

  it('keeps declared policy separate from inactive automation', async () => {
    await declareHooks();

    expect(await collectRepositoryContext()).toEqual({
      root,
      hooks: {
        declared: true,
        active: false,
        installationAvailable: true,
      },
      capabilities: [
        {
          kind: 'format',
          source: 'repository-hooks',
          management: 'repository',
          automation: {
            trigger: 'pre-commit',
            active: false,
          },
        },
        {
          kind: 'test',
          source: 'repository-hooks',
          automation: {
            trigger: 'pre-push',
            active: false,
          },
        },
      ],
    });
  });

  it('marks hook automation active without changing the repository policy', async () => {
    await declareHooks();
    await git('config', '--local', 'core.hooksPath', '.githooks');

    expect(await collectRepositoryContext()).toEqual({
      root,
      hooks: {
        declared: true,
        active: true,
        installationAvailable: true,
      },
      capabilities: [
        {
          kind: 'format',
          source: 'repository-hooks',
          management: 'repository',
          automation: {
            trigger: 'pre-commit',
            active: true,
          },
        },
        {
          kind: 'test',
          source: 'repository-hooks',
          automation: {
            trigger: 'pre-push',
            active: true,
          },
        },
      ],
    });
  });

  it('recognizes declared hooks even when no installer is available', async () => {
    const directory = path.join(root, '.githooks');

    await fs.mkdir(directory);
    await fs.writeFile(path.join(directory, 'pre-commit'), '#!/bin/sh\nstandardizer fix\n');

    expect(await collectRepositoryContext()).toEqual({
      root,
      hooks: {
        declared: true,
        active: false,
        installationAvailable: false,
      },
      capabilities: [
        {
          kind: 'format',
          source: 'repository-hooks',
          management: 'repository',
          automation: {
            trigger: 'pre-commit',
            active: false,
          },
        },
      ],
    });
  });

  it('detects validation automation independently from tests and formatting', async () => {
    const directory = path.join(root, '.githooks');

    await fs.mkdir(directory);
    await fs.writeFile(path.join(directory, 'pre-push'), '#!/bin/sh\ncargo clippy --locked\n');

    expect(await collectRepositoryContext()).toEqual({
      root,
      hooks: {
        declared: true,
        active: false,
        installationAvailable: false,
      },
      capabilities: [
        {
          kind: 'validate',
          source: 'repository-hooks',
          automation: {
            trigger: 'pre-push',
            active: false,
          },
        },
      ],
    });
  });
});

async function declareHooks(): Promise<void> {
  const directory = path.join(root, '.githooks');

  await fs.mkdir(directory);
  await fs.writeFile(path.join(directory, 'install'), '#!/bin/sh\n');
  await fs.writeFile(path.join(directory, 'pre-commit'), '#!/bin/sh\nstandardizer fix\n');
  await fs.writeFile(path.join(directory, 'pre-push'), '#!/bin/sh\n./scripts/tests/test-integration.sh\n');
}

async function git(...args: string[]): Promise<void> {
  const { spawn } = await import('node:child_process');

  await new Promise<void>((resolve, reject) => {
    const child = spawn('git', args, { cwd: root, stdio: 'ignore' });

    child.on('error', reject);
    child.on('close', (code) => (code === 0 ? resolve() : reject(new Error(`git exited ${code}`))));
  });
}
