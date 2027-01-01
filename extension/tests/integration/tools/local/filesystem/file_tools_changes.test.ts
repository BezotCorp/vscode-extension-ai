import * as fs from 'node:fs/promises';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../../support/fake_vscode')).fakeVscode);
vi.mock('../../../../../src/i18n', () => ({ t: (key: string) => key }));

import { PermissionError, PermissionStore } from '../../../../../src/permissions';
import { MAX_FILES_PER_CALL } from '../../../../../src/tools/local/filesystem/batch_file_limits';
import { DeleteFileTool } from '../../../../../src/tools/local/filesystem/delete_file_tool';
import { DeleteFilesTool } from '../../../../../src/tools/local/filesystem/delete_files_tool';
import { FileVersionTracker } from '../../../../../src/tools/local/filesystem/file_version_tracker';
import { MoveFileTool } from '../../../../../src/tools/local/filesystem/move_file_tool';
import { MoveFilesTool } from '../../../../../src/tools/local/filesystem/move_files_tool';
import { findProtectedTreeEntry } from '../../../../../src/tools/local/filesystem/protected_tree_entry';
import { ReadFileTool } from '../../../../../src/tools/local/filesystem/read_file_tool';
import { ReadFilesTool } from '../../../../../src/tools/local/filesystem/read_files_tool';
import type { SecurityService } from '../../../../../src/tools/security_service';
import { ToolAccessGuard } from '../../../../../src/tools/tool_access_guard';
import { FakeUri, fakeVscode, openFolder } from '../../../../support/fake_vscode';
import { prepareTestEnvironment } from '../../../../support/test_environment';

const guard = {
  assertReadable: vi.fn(async (..._args: unknown[]) => ({ revalidate: async () => undefined })),
  assertPath: vi.fn(async (..._args: unknown[]) => ({ revalidate: async () => undefined })),
  assertMove: vi.fn(async (..._args: unknown[]) => ({ revalidate: async () => undefined })),
  isProtected: vi.fn((target: string) => path.basename(target) === '.env'),
};

let base: string | undefined;
let folder: string;

const asGuard = () => guard as unknown as SecurityService;
const realGuard = () =>
  new ToolAccessGuard(
    new PermissionStore({ get: (_key: string, fallback: unknown) => fallback } as never),
    () => 'auto',
  );
const exists = (relative: string) =>
  fs.stat(path.join(folder, relative)).then(
    () => true,
    () => false,
  );

async function prepareScenario(scenario: string): Promise<void> {
  base = await prepareTestEnvironment('filesystem', 'changes', scenario);
  folder = path.join(base, 'ws');
  openFolder(folder);
}

describe('file tools that change the tree', () => {
  beforeEach(() => {
    for (const mock of Object.values(guard)) {
      mock.mockClear();
    }
  });

  afterEach(async () => {
    vi.restoreAllMocks();

    if (base !== undefined) {
      await fs.rm(base, { recursive: true, force: true });
      base = undefined;
    }
  });

  describe('delete_file', () => {
    it('removes a file, after asking the guard for a deletion of that exact path', async () => {
      await prepareScenario('single-file');
      const result = await new DeleteFileTool(asGuard()).execute({ path: 'a.txt' });

      expect(result).toMatchObject({ status: 'success', details: { wasDirectory: false } });
      expect(await exists('a.txt')).toBe(false);
      expect(guard.assertPath.mock.calls[0]?.[1]).toBe('delete');
    });

    it('removes a folder with what it contains', async () => {
      await prepareScenario('nested-directory');
      const result = await new DeleteFileTool(asGuard()).execute({ path: 'dir' });

      expect(result.details).toMatchObject({ wasDirectory: true });
      expect(await exists('dir')).toBe(false);
    });

    it('keeps a folder holding a protected file until the user accepts, whatever the mode', async () => {
      await prepareScenario('protected-descendant');
      const dialog = vi.spyOn(fakeVscode.window, 'showWarningMessage');

      await expect(new DeleteFileTool(realGuard()).execute({ path: 'dir' })).rejects.toMatchObject({
        reason: 'permission_not_decided',
      });
      expect(dialog).toHaveBeenCalledOnce();
      expect(await exists('dir/sub/.env')).toBe(true);
    });

    it('does not search inside a folder that is protected as a whole', async () => {
      await prepareScenario('protected-directory');
      const listed = vi.spyOn(fakeVscode.workspace.fs, 'readDirectory');

      await expect(new DeleteFileTool(realGuard()).execute({ path: '.env' })).rejects.toMatchObject({
        reason: 'permission_not_decided',
      });
      expect(listed).not.toHaveBeenCalled();
    });

    it('refuses a file or a folder with unsaved changes, and touches nothing', async () => {
      await prepareScenario('dirty-directory');
      fakeVscode.workspace.textDocuments = [
        { uri: FakeUri.file(path.join(folder, 'dir', 'a.txt')), isDirty: true, getText: () => '' },
      ];

      expect(await new DeleteFileTool(asGuard()).execute({ path: 'dir' })).toMatchObject({
        reason: 'unsaved_changes',
        executed: false,
      });
      expect(await exists('dir/a.txt')).toBe(true);
    });

    it('deletes nothing when the guard refuses', async () => {
      await prepareScenario('single-file');
      guard.assertPath.mockRejectedValueOnce(new PermissionError('user_refused', 'user_refused', 'no'));

      await expect(new DeleteFileTool(asGuard()).execute({ path: 'a.txt' })).rejects.toBeInstanceOf(PermissionError);
      expect(await exists('a.txt')).toBe(true);
    });
  });

  describe('move_file', () => {
    it('moves a file, asking the guard about the move', async () => {
      await prepareScenario('movable-file');
      const result = await new MoveFileTool(asGuard())
        .execute({ from: 'a.txt', to: 'sub/b.txt' })
        .catch((error) => error);

      // The destination folder does not exist yet: the move fails and the source stays where it was.
      expect(result).toBeInstanceOf(Error);
      expect(await exists('a.txt')).toBe(true);
      expect(guard.assertMove).toHaveBeenCalledTimes(1);
    });

    it('moves and renames inside an existing folder', async () => {
      await prepareScenario('destination-directory');
      const result = await new MoveFileTool(asGuard()).execute({ from: 'a.txt', to: 'sub/b.txt' });

      expect(result).toMatchObject({
        status: 'success',
        resource: `${path.join(folder, 'a.txt')} -> ${path.join(folder, 'sub', 'b.txt')}`,
      });
      expect(await fs.readFile(path.join(folder, 'sub', 'b.txt'), 'utf8')).toBe('content');
      expect(await exists('a.txt')).toBe(false);
    });

    it('never overwrites an existing destination', async () => {
      await prepareScenario('existing-destination');
      await expect(new MoveFileTool(asGuard()).execute({ from: 'a.txt', to: 'b.txt' })).rejects.toMatchObject({
        code: 'FileExists',
      });
      expect(await fs.readFile(path.join(folder, 'b.txt'), 'utf8')).toBe('two');
    });

    it('refuses a source with unsaved changes', async () => {
      await prepareScenario('single-file');
      fakeVscode.workspace.textDocuments = [
        { uri: FakeUri.file(path.join(folder, 'a.txt')), isDirty: true, getText: () => '' },
      ];

      expect(await new MoveFileTool(asGuard()).execute({ from: 'a.txt', to: 'b.txt' })).toMatchObject({
        reason: 'unsaved_changes',
      });
      expect(guard.assertMove).not.toHaveBeenCalled();
    });

    it('keeps a folder in place when the move would reveal or hide a protected file', async () => {
      await prepareScenario('protected-move');

      await expect(new MoveFileTool(realGuard()).execute({ from: 'dir', to: 'moved' })).rejects.toMatchObject({
        reason: 'permission_not_decided',
      });
      expect(await exists('dir/.env')).toBe(true);
    });
  });

  describe('findProtectedTreeEntry', () => {
    const isProtected = (target: string) => path.basename(target) === '.env';
    const root = () => FakeUri.file(path.join(folder, 'tree')) as never;

    it('finds the first protected file in a nested tree', async () => {
      await prepareScenario('nested-protected-tree');
      const found = await findProtectedTreeEntry(root(), isProtected);

      expect(found?.source.fsPath).toBe(path.join(folder, 'tree', 'a', 'b', '.env'));
      expect(found?.isDirectory).toBe(false);
      expect(found?.destination).toBeUndefined();
    });

    it('finds a protected folder as such', async () => {
      await prepareScenario('protected-tree-root');
      expect((await findProtectedTreeEntry(root(), isProtected))?.isDirectory).toBe(true);
    });

    it('also looks at the corresponding destination path', async () => {
      await prepareScenario('destination-protection');
      const found = await findProtectedTreeEntry(
        root(),
        (target) => target.endsWith(path.join('dest', 'a', '.keep')),
        undefined,
        FakeUri.file(path.join(folder, 'dest')) as never,
      );

      expect(found?.source.fsPath).toBe(path.join(folder, 'tree', 'a', '.keep'));
      expect(found?.destination?.fsPath).toBe(path.join(folder, 'dest', 'a', '.keep'));
    });

    it('finds nothing in a clean tree', async () => {
      await prepareScenario('clean-tree');
      expect(await findProtectedTreeEntry(root(), isProtected)).toBeUndefined();
    });

    it('does not go through a symbolic link to a folder', async () => {
      await prepareScenario('directory-alias');
      await fs.symlink(
        path.join(folder, 'outside'),
        path.join(folder, 'tree', 'link'),
        process.platform === 'win32' ? 'junction' : 'dir',
      );

      expect(await findProtectedTreeEntry(root(), isProtected)).toBeUndefined();
    });

    it('stops when the request is cancelled', async () => {
      await prepareScenario('cancellable-tree');
      const controller = new AbortController();

      controller.abort();

      await expect(findProtectedTreeEntry(root(), isProtected, controller.signal)).rejects.toThrow(
        'Generation aborted',
      );
    });
  });

  describe('plural tools', () => {
    const versions = () => new FileVersionTracker();
    const readMany = () => new ReadFilesTool(new ReadFileTool(asGuard(), versions()));

    it('takes the identity and the permission of the singular tool', () => {
      const tool = new DeleteFilesTool(new DeleteFileTool(asGuard()));

      expect(tool).toMatchObject({
        id: 'delete_files',
        permissionKey: 'delete_file',
        permissionDefault: 'ask',
        readOnlyCompatible: false,
        editsFiles: true,
      });
      expect(new MoveFilesTool(new MoveFileTool(asGuard())).permissionKey).toBe('move_file');
    });

    it('runs each item through the singular tool, in order, and succeeds when all succeed', async () => {
      await prepareScenario('two-readable-files');
      const result = await readMany().execute({ files: [{ path: 'a.txt' }, { path: 'b.txt' }] });
      const results = (result.details as { results: { content: string }[] }).results;

      expect(result).toMatchObject({ status: 'success', message: '2 of 2 succeeded.' });
      expect(results.map((item) => item.content)).toEqual(['AAA', 'BBB']);
    });

    it('accepts the list as a JSON string', async () => {
      await prepareScenario('single-file');
      expect((await readMany().execute({ files: '[{"path":"a.txt"}]' })).status).toBe('success');
    });

    it('refuses an empty list, a list that is too long, and a value that is not a list', async () => {
      await prepareScenario('empty');
      for (const files of [[], Array.from({ length: MAX_FILES_PER_CALL + 1 }, () => ({ path: 'a' })), 'nope', 3]) {
        expect(await readMany().execute({ files })).toMatchObject({ reason: 'invalid_arguments', executed: false });
      }
    });

    it('does not stop at an item that fails, and reports a partial failure with each outcome', async () => {
      await prepareScenario('single-file');
      const result = await readMany().execute({ files: [{ path: 'missing.txt' }, { path: 'a.txt' }] });

      expect(result).toMatchObject({
        status: 'error',
        reason: 'partial_failure',
        executed: true,
        retryable: true,
        details: { total: 2, succeeded: 1, failed: 1 },
      });
      expect((result.details as { results: { reason?: string }[] }).results[0]?.reason).toBe('not_found');
    });

    it('reports that every item failed', async () => {
      await prepareScenario('empty');
      const result = await readMany().execute({ files: [{ path: 'x.txt' }, { path: 'y.txt' }] });

      expect(result).toMatchObject({ status: 'error', reason: 'all_failed', executed: false });
    });

    it('refuses an item whose arguments are invalid without running it', async () => {
      await prepareScenario('single-file');
      const result = await readMany().execute({ files: [{ nothing: 1 }, { path: 'a.txt' }] });
      const results = (result.details as { results: { reason?: string }[] }).results;

      expect(results[0]?.reason).toBe('invalid_arguments');
      expect(result.reason).toBe('partial_failure');
    });

    it('turns a refusal in one item into a denied outcome for that item only', async () => {
      await prepareScenario('two-files');
      guard.assertReadable.mockRejectedValueOnce(new PermissionError('user_refused', 'user_refused', 'no'));

      const result = await readMany().execute({ files: [{ path: 'a.txt' }, { path: 'b.txt' }] });
      const results = (result.details as { results: { status: string }[] }).results;

      expect(results.map((item) => item.status)).toEqual(['denied', 'success']);
    });

    it('makes the whole call uncertain when one item is uncertain', async () => {
      await prepareScenario('empty');
      const single = new ReadFileTool(asGuard(), versions());

      vi.spyOn(single, 'execute').mockResolvedValueOnce({
        status: 'unknown',
        operation: 'read_file',
        executed: 'unknown',
        retryable: false,
      });

      const result = await new ReadFilesTool(single).execute({ files: [{ path: 'a.txt' }] });

      expect(result).toMatchObject({ status: 'unknown', executed: 'unknown' });
    });

    it('does not start the items left once the request is cancelled', async () => {
      await prepareScenario('single-file');
      const controller = new AbortController();

      controller.abort();

      const result = await readMany().execute({ files: [{ path: 'a.txt' }] }, { signal: controller.signal });

      expect((result.details as { results: { status: string }[] }).results[0]?.status).toBe('cancelled');
    });

    it('gives each item a share of the size limit so that the whole result fits', async () => {
      await prepareScenario('large-files');
      const result = await readMany().execute(
        { files: [{ path: 'a.txt' }, { path: 'b.txt' }] },
        { maxResultChars: 3_000 },
      );

      expect(JSON.stringify(result).length).toBeLessThanOrEqual(3_000);
    });
  });
});
