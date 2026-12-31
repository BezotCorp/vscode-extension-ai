import { describe, expect, it } from 'vitest';

import { compactHistory } from '../../../src/chat/compact_history';
import { replayToolRound } from '../../../src/chat/replay_tool_round';

const SHA = 'd'.repeat(64);

describe('replayToolRound', () => {
  it('keeps observations internally until context compaction', () => {
    const replayed = replayToolRound({
      content: '',
      calls: [
        {
          name: 'read_file',
          arguments: {},
          result: 'ok',
          observations: [{ path: 'a', sha: SHA, complete: true, origin: 'read' }],
        },
      ],
    });

    expect(replayed.calls[0]?.observations).toEqual([{ path: 'a', sha: SHA, complete: true, origin: 'read' }]);

    const compacted = compactHistory([{ role: 'assistant', content: '', toolRounds: [replayed] }]);

    expect(compacted[0]?.toolRounds?.[0]?.calls[0]).not.toHaveProperty('observations');
    expect(compacted[0]?.toolRounds?.[0]?.calls[0]?.result).toBe('ok');
    expect(replayed.calls[0]?.observations).toHaveLength(1);
  });
});
