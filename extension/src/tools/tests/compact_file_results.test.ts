import { describe, expect, it } from 'vitest';
import { compactFileResults } from '../compact_file_results';
import type { ToolRound } from '../tool_round';

function read(path: string, sha: string, content: string, complete = true): ToolRound['calls'][number] {
  return {
    name: 'read_file',
    arguments: { path },
    result: JSON.stringify({
      operation: 'read_file',
      status: 'success',
      resource: path,
      executed: true,
      retryable: false,
      content,
    }),
    observations: [
      {
        path,
        sha,
        complete,
        origin: 'read',
        ...(!complete && { text: content }),
      },
    ],
  };
}

describe('file context compaction', () => {
  const oldSha = 'a'.repeat(64);
  const newSha = 'b'.repeat(64);

  it('omits superseded content without modifying stored results', () => {
    const older = read('/w/a.ts', oldSha, 'old content');
    const newer = read('/w/a.ts', newSha, 'new content');
    const original = JSON.stringify([older, newer]);
    const results = compactFileResults([older, newer]);

    expect(results[0]).not.toContain('old content');
    expect(results[0]).toContain('contextContentSuperseded');
    expect(results[1]).toBe(newer.result);
    expect(JSON.stringify([older, newer])).toBe(original);
  });

  it('does not replace a complete view with a partial view', () => {
    const older = read('/w/a.ts', oldSha, 'old content');
    const newer = read('/w/a.ts', newSha, 'new fragment', false);

    expect(compactFileResults([older, newer])).toEqual([older.result, newer.result]);
  });

  it('keeps observations of different files', () => {
    const first = read('/w/a.ts', oldSha, 'first');
    const second = read('/w/b.ts', newSha, 'second');

    expect(compactFileResults([first, second])).toEqual([first.result, second.result]);
  });

  it('does not rely on a truncated historical result', () => {
    const older = read('/w/a.ts', oldSha, 'old content');
    const newer = read('/w/a.ts', newSha, 'new content');

    newer.result = newer.result.slice(0, 20);

    expect(compactFileResults([older, newer])[0]).toBe(older.result);
  });

  it('reduces the serialized context size', () => {
    const calls = [read('/w/a.ts', oldSha, 'a'.repeat(20_000)), read('/w/a.ts', newSha, 'b'.repeat(20_000))];
    const before = JSON.stringify(calls.map((call) => call.result)).length;
    const after = JSON.stringify(compactFileResults(calls)).length;

    expect(after).toBeLessThan(before * 0.6);
  });
});
