import * as fs from 'node:fs/promises';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../../../tests/support/fake_vscode')).fakeVscode);

import { openFolder } from '../../../../../tests/support/fake_vscode';
import { prepareTestEnvironment } from '../../../../../tests/support/test_environment';
import { resolveCodePathPlan } from '../resolve_code_path_plan';

let environment: string;

describe('resolveCodePathPlan', () => {
  beforeEach(async () => {
    environment = await prepareTestEnvironment('rust', 'cargo', 'library');
  });

  afterEach(async () => {
    await fs.rm(environment, { recursive: true, force: true });
  });

  it('names the package Cargo would act on, even above the window folder', async () => {
    const sources = path.join(environment, 'src');

    openFolder(sources);

    expect(await resolveCodePathPlan(path.join(sources, 'lib.rs'))).toMatchObject({
      kind: 'rust',
      packageRoot: environment,
    });
  });
});
