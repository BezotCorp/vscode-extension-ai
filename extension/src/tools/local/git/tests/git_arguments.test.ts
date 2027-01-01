import { describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../../../tests/support/fake_vscode')).fakeVscode);

import { MAX_MESSAGE_CHARS } from '../git_argument_constants';
import { readBoolean, readBranchName, readCount, readMessage, readRemote, readRevision } from '../git_arguments';

describe('readRevision', () => {
  it('accepts ordinary revisions and ranges', () => {
    for (const value of ['HEAD', 'HEAD~2', 'main..feature', 'v1.2.3', 'origin/main', 'a1b2c3d', 'HEAD@{1}', 'main^']) {
      expect(readRevision({ r: value }, 'r')).toBe(value);
    }
  });

  it('has no revision when none is given', () => {
    expect(readRevision({}, 'r')).toBeUndefined();
    expect(readRevision({ r: '  ' }, 'r')).toBeUndefined();
  });

  it('refuses what could become an option, read a file at a revision, or hold a space', () => {
    for (const value of ['--output=/tmp/x', '-p', 'HEAD:secret.env', 'a b', 'x;y', '.hidden', 'a'.repeat(201)]) {
      expect(readRevision({ r: value }, 'r')).toBeInstanceOf(Error);
    }
  });
});

describe('readBranchName', () => {
  it('accepts ordinary branch names', () => {
    for (const value of ['main', 'feature/login', 'fix-1.2', 'release_3']) {
      expect(readBranchName({ b: value }, 'b')).toBe(value);
    }
  });

  it('has no name when none is given', () => {
    expect(readBranchName({}, 'b')).toBeUndefined();
  });

  it('refuses names git or the command line would misread', () => {
    for (const value of ['-d', 'a..b', 'ends/', 'x.lock', 'with space', 'a:b', 'x'.repeat(101), '/abs']) {
      expect(readBranchName({ b: value }, 'b')).toBeInstanceOf(Error);
    }
  });
});

describe('readRemote', () => {
  it('defaults to origin and accepts the name of a remote', () => {
    expect(readRemote({}, 'remote')).toBe('origin');
    expect(readRemote({ remote: 'upstream' }, 'remote')).toBe('upstream');
  });

  it('refuses a URL, a path, or an option', () => {
    for (const value of ['https://example.com/x.git', '../x', '-o', 'git@host:x', 'a b']) {
      expect(readRemote({ remote: value }, 'remote')).toBeInstanceOf(Error);
    }
  });
});

describe('readCount', () => {
  it('uses the fallback when absent and accepts a value in range', () => {
    expect(readCount({}, 'n', 20, 100)).toBe(20);
    expect(readCount({ n: 5 }, 'n', 20, 100)).toBe(5);
    expect(readCount({ n: '7' }, 'n', 20, 100)).toBe(7);
    expect(readCount({ n: 100 }, 'n', 20, 100)).toBe(100);
  });

  it('refuses a value out of range', () => {
    expect(readCount({ n: 0 }, 'n', 20, 100)).toBeInstanceOf(Error);
    expect(readCount({ n: 101 }, 'n', 20, 100)).toBeInstanceOf(Error);
    expect(readCount({ n: -3 }, 'n', 20, 100)).toBeInstanceOf(Error);
  });
});

describe('readMessage', () => {
  it('returns the trimmed message', () => {
    expect(readMessage({ message: '  fix: a bug \n' }, 'message')).toBe('fix: a bug');
  });

  it('refuses an empty, non-text, null-containing or too long message', () => {
    for (const value of ['', '   ', 3, undefined, 'a\u0000b', 'x'.repeat(MAX_MESSAGE_CHARS + 1)]) {
      expect(readMessage({ message: value }, 'message')).toBeInstanceOf(Error);
    }
  });

  it('accepts a message of the largest size', () => {
    expect(readMessage({ message: 'x'.repeat(MAX_MESSAGE_CHARS) }, 'message')).toHaveLength(MAX_MESSAGE_CHARS);
  });
});

describe('readBoolean', () => {
  it('is true only for true or "true"', () => {
    expect(readBoolean({ a: true }, 'a')).toBe(true);
    expect(readBoolean({ a: 'true' }, 'a')).toBe(true);
    expect(readBoolean({ a: 'yes' }, 'a')).toBe(false);
    expect(readBoolean({ a: 1 }, 'a')).toBe(false);
    expect(readBoolean({}, 'a')).toBe(false);
    expect(readBoolean(null, 'a')).toBe(false);
  });
});
