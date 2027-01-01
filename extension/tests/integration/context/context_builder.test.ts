import * as fs from 'node:fs/promises';
import * as path from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { prepareTestEnvironment } from '../../support/test_environment';

const host = vi.hoisted(() => ({ editor: undefined as unknown }));

vi.mock('vscode', () => ({
  Uri: { parse: () => undefined },
  window: {
    get activeTextEditor() {
      return host.editor;
    },
  },
  workspace: {
    get workspaceFolders() {
      return undefined;
    },
    getConfiguration: () => ({ inspect: () => ({ globalValue: [] }) }),
  },
}));

import { buildAiContext } from '../../../src/context/context_builder';

const editor = (fsPath: string, text: string, extra: object = {}, scheme = 'file') => ({
  document: { uri: { scheme, fsPath }, languageId: 'typescript', isUntitled: false, getText: () => text, ...extra },
});

describe('buildAiContext', () => {
  beforeEach(() => {
    host.editor = undefined;
  });

  it('has no active file when no editor is open', async () => {
    expect(await buildAiContext()).toEqual({ editor: { activeFile: undefined } });
  });

  it('keeps repository context supplied by the application composition layer', async () => {
    const repository = {
      root: '/w',
      instructions: {
        source: 'AGENTS.md' as const,
        state: 'raw' as const,
        sha: 'a'.repeat(64),
        content: 'Use feat:, fix: or chore:.',
        analysisUnavailable: false,
      },
    };

    expect((await buildAiContext(repository)).repository).toEqual(repository);
  });

  it('describes the active file with its path, its language and its content', async () => {
    host.editor = editor('/w/a.ts', 'const a = 1;');

    expect((await buildAiContext()).editor.activeFile).toEqual({
      path: '/w/a.ts',
      languageId: 'typescript',
      content: 'const a = 1;',
    });
  });

  it('cuts a file that is too long, and says so', async () => {
    host.editor = editor('/w/a.ts', 'x'.repeat(50_000));

    const content = (await buildAiContext()).editor.activeFile?.content ?? '';

    expect(content.length).toBeLessThan(50_000);
    expect(content).toContain('Content truncated');
  });

  it('shows a protected file by its path only, with its content withheld', async () => {
    host.editor = editor('/w/.env', 'SECRET=1');

    const file = (await buildAiContext()).editor.activeFile;

    expect(file).toEqual({ path: '/w/.env', languageId: 'typescript', withheld: 'protected' });
    expect(file).not.toHaveProperty('content');
  });

  it('withholds the protected buffer after the human opens a directory alias', async () => {
    const systemEnvironment = await prepareTestEnvironment('filesystem', 'editor-protection');

    try {
      const humanAlias = path.join(systemEnvironment, 'alias');

      await fs.symlink(
        path.join(systemEnvironment, '.ssh'),
        humanAlias,
        process.platform === 'win32' ? 'junction' : 'dir',
      );

      const humanPath = path.join(humanAlias, 'document.txt');

      host.editor = editor(humanPath, 'synthetic protected document');

      expect((await buildAiContext()).editor.activeFile).toEqual({
        path: humanPath,
        languageId: 'typescript',
        withheld: 'protected',
      });
    } finally {
      await fs.rm(systemEnvironment, { recursive: true, force: true });
    }
  });

  it('ignores an unsaved new file, and a file that is not on the local filesystem', async () => {
    host.editor = editor('/w/new', 'x', { isUntitled: true });
    expect((await buildAiContext()).editor.activeFile).toBeUndefined();

    host.editor = editor('/repo/a.ts', 'x', {}, 'vscode-vfs');
    expect((await buildAiContext()).editor.activeFile).toBeUndefined();
  });
});
