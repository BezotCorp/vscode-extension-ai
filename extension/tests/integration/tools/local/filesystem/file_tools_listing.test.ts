import * as fs from 'node:fs/promises';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../../support/fake_vscode')).fakeVscode);
vi.mock('../../../../../src/i18n', () => ({ t: (key: string) => key }));

import { PermissionError } from '../../../../../src/permissions';
import { FileVersionTracker } from '../../../../../src/tools/local/filesystem/file_version_tracker';
import { MAX_ENTRIES } from '../../../../../src/tools/local/filesystem/list_files_constants';
import { ListFilesTool } from '../../../../../src/tools/local/filesystem/list_files_tool';
import { ReadFileTool } from '../../../../../src/tools/local/filesystem/read_file_tool';
import { MAX_MATCHES } from '../../../../../src/tools/local/filesystem/search_text_limits';
import { SearchTextTool } from '../../../../../src/tools/local/filesystem/search_text_tool';
import type { SecurityService } from '../../../../../src/tools/security_service';
import { FakeUri, fakeVscode, openFolder } from '../../../../support/fake_vscode';
import { prepareTestEnvironment } from '../../../../support/test_environment';

const guard = {
  assertReadable: vi.fn(async (..._args: unknown[]) => undefined),
  assertPath: vi.fn(async (..._args: unknown[]) => undefined),
};

let base: string | undefined;
let folder: string;

const list = () => new ListFilesTool(guard as unknown as SecurityService);
const search = () =>
  new SearchTextTool(
    guard as unknown as SecurityService,
    new ReadFileTool(guard as unknown as SecurityService, new FileVersionTracker()),
  );

async function prepareScenario(scenario: string): Promise<void> {
  base = await prepareTestEnvironment('filesystem', 'listing', scenario);
  folder = path.join(base, 'ws');
  openFolder(folder);
}

describe('file tools that look around', () => {
  beforeEach(() => {
    guard.assertReadable.mockReset();
    guard.assertPath.mockReset();
  });

  afterEach(async () => {
    if (base !== undefined) {
      await fs.rm(base, { recursive: true, force: true });
      base = undefined;
    }
  });

  describe('list_files', () => {
    it('needs one explicit scope', async () => {
      await prepareScenario('empty');
      for (const input of [{}, { all: true, paths: ['src'] }, { all: false }, { all: 'yes' }, { paths: [' '] }]) {
        expect(await list().execute(input)).toMatchObject({ reason: 'invalid_arguments', executed: false });
      }
    });

    it('lists folders first, then files, sorted, indented by depth', async () => {
      await prepareScenario('sorted-tree');
      const result = await list().execute({ paths: ['.'] });

      expect(result.content).toBe(
        ['./', '  src/', '    lib/', '      c.ts', '    a.ts', '    b.ts', '  readme.md'].join('\n'),
      );
      expect(result.details).toMatchObject({ scope: 'paths', entries: 6, truncated: false, includeIgnored: false });
    });

    it('lists the whole window under the name of its folder', async () => {
      await prepareScenario('single-file');
      const result = await list().execute({ all: true });

      expect(result.content).toBe(`${path.basename(folder)}/\n  a.txt`);
      expect(result.resource).toBe('current_window');
    });

    it('omits generated folders unless asked, and says which', async () => {
      await prepareScenario('ignored-tree');
      const normal = await list().execute({ paths: ['.'] });
      const everything = await list().execute({ paths: ['.'], includeIgnored: true });

      expect(normal.content).not.toContain('node_modules');
      expect((normal.details as { ignoredDirectories: string[] }).ignoredDirectories).toContain('node_modules');
      expect(everything.content).toContain('node_modules/');
      expect((everything.details as { ignoredDirectories: string[] }).ignoredDirectories).toEqual([]);
    });

    it('does not walk into a symbolic link to a folder', async () => {
      await prepareScenario('directory-alias');
      await fs.symlink(
        path.join(folder, 'real'),
        path.join(folder, 'link'),
        process.platform === 'win32' ? 'junction' : 'dir',
      );

      const content = (await list().execute({ paths: ['.'] })).content ?? '';

      expect(content).toContain('link/');
      expect(content.match(/inner\.txt/g)).toHaveLength(1);
    });

    it('lists each requested folder once and keeps its label', async () => {
      await prepareScenario('two-folders');
      const result = await list().execute({ paths: ['a/', 'b', 'a/'] });

      expect(result.content).toBe('a/\n  x.txt\n\nb/\n  y.txt');
    });

    it('reports an empty folder', async () => {
      await prepareScenario('empty-folder');
      expect((await list().execute({ paths: ['empty'] })).content).toBe('empty/');
    });

    it('stops at the entry limit and says so', async () => {
      await prepareScenario('entry-limit');
      const result = await list().execute({ paths: ['many'] });

      expect(result.details).toMatchObject({ entries: MAX_ENTRIES, truncated: true });
    });

    it('tells a missing folder from a file', async () => {
      await prepareScenario('single-file');
      expect(await list().execute({ paths: ['missing'] })).toMatchObject({ reason: 'not_found', retryable: true });
      expect(await list().execute({ paths: ['a.txt'] })).toMatchObject({ reason: 'not_a_directory' });
    });

    it('has nothing to list when no folder is open', async () => {
      await prepareScenario('empty');
      fakeVscode.workspace.workspaceFolders = undefined;

      expect(await list().execute({ all: true })).toMatchObject({ reason: 'no_current_window' });
    });

    it('asks the guard for every folder it lists', async () => {
      await prepareScenario('folder-access');
      await list().execute({ paths: ['a'] });

      expect(guard.assertReadable).toHaveBeenCalledTimes(1);
      expect(guard.assertReadable.mock.calls[0]?.[2]).toBe(true);
    });

    it('is cancelled before it lists anything when the request was cancelled', async () => {
      await prepareScenario('empty');
      const controller = new AbortController();

      controller.abort();

      expect(await list().execute({ paths: ['.'] }, { signal: controller.signal })).toMatchObject({
        status: 'cancelled',
        executed: false,
      });
    });
  });

  describe('search_text', () => {
    it('needs a query', async () => {
      await prepareScenario('empty');
      expect(await search().execute({ query: ' ' })).toMatchObject({ reason: 'invalid_arguments' });
    });

    it('finds matching lines without regard to case, with file and line number', async () => {
      await prepareScenario('matching-lines');
      const result = await search().execute({ query: 'needle' });

      expect(result.content).toBe('src/a.ts:2: The NEEDLE is here');
      expect(result.details).toMatchObject({ matches: 1, filesScanned: 2, matchLimitReached: false });
    });

    it('reports when nothing matches', async () => {
      await prepareScenario('no-match');
      expect((await search().execute({ query: 'zzz' })).content).toBe('No matches found.');
    });

    it('restricts the files with a glob', async () => {
      await prepareScenario('glob-files');
      expect((await search().execute({ query: 'needle', glob: 'src/**/*.ts' })).content).toBe('src/a.ts:1: needle');
    });

    it('skips generated folders unless asked', async () => {
      await prepareScenario('ignored-file');
      expect((await search().execute({ query: 'needle' })).content).toBe('No matches found.');
      expect((await search().execute({ query: 'needle', includeIgnored: true })).content).toContain(
        'node_modules/x.js:1',
      );
    });

    it('skips a binary file and counts it', async () => {
      await prepareScenario('binary-file');
      const result = await search().execute({ query: 'needle' });

      expect(result.content).toBe('No matches found.');
      expect(result.details).toMatchObject({ filesScanned: 0, filesSkippedBinaryLargeOrUnreadable: 1 });
    });

    it('searches the unsaved content of an open editor', async () => {
      await prepareScenario('editor-buffer');
      fakeVscode.workspace.textDocuments = [
        { uri: FakeUri.file(path.join(folder, 'a.ts')), isDirty: true, getText: () => 'edited needle text' },
      ];

      const result = await search().execute({ query: 'needle' });

      expect(result.content).toBe('a.ts:1: edited needle text');
      expect(result.details).toMatchObject({ filesFromEditorBuffers: 1 });
    });

    it('stops at the match limit and says so', async () => {
      await prepareScenario('match-limit');
      const result = await search().execute({ query: 'needle' });

      expect(result.content?.split('\n')).toHaveLength(MAX_MATCHES);
      expect(result.details).toMatchObject({ matches: MAX_MATCHES, matchLimitReached: true });
    });

    it('tells the model which files the user refused to let it read, and goes on with the others', async () => {
      await prepareScenario('partial-refusal');
      guard.assertReadable.mockImplementation(async (_tool, resolved) => {
        if (String(resolved).endsWith('secret.txt')) {
          throw new PermissionError('user_refused', 'user_refused', 'no');
        }
      });

      const result = await search().execute({ query: 'needle' });

      expect(result.content).toContain('open.txt:1: needle');
      expect(result.content).toContain('1 file(s) were NOT searched');
      expect(result.content).toContain('secret.txt');
      expect(result.details).toMatchObject({ filesRefusedByUser: 1 });
    });

    it('lets any other refusal stop the search', async () => {
      await prepareScenario('needle-file');
      guard.assertReadable.mockRejectedValue(new PermissionError('policy', 'read_only_mode', 'no'));

      await expect(search().execute({ query: 'needle' })).rejects.toMatchObject({ reason: 'read_only_mode' });
    });

    it('is cancelled without reporting an incomplete result', async () => {
      await prepareScenario('needle-file');
      const controller = new AbortController();

      controller.abort();

      expect(await search().execute({ query: 'needle' }, { signal: controller.signal })).toMatchObject({
        status: 'cancelled',
        reason: 'cancelled_by_user',
      });
    });

    it('does not remember anything as seen by the model', async () => {
      await prepareScenario('needle-file');
      const versions = new FileVersionTracker();
      const tool = new SearchTextTool(
        guard as unknown as SecurityService,
        new ReadFileTool(guard as unknown as SecurityService, versions),
      );

      await tool.execute({ query: 'needle' });

      expect(versions.takeObservations()).toEqual([]);
      expect(versions.hasSeen(path.join(folder, 'a.txt'))).toBe(false);
    });
  });
});
