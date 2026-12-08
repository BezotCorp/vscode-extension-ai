import { describe, expect, it, vi } from 'vitest';

import type { ModelAnalysisClient } from '../../analysis/model_analysis_client';
import { AgentsInstructionAnalyzer } from '../agents_instruction_analyzer';

describe('AgentsInstructionAnalyzer', () => {
  it('turns the model JSON into repository instructions with explicit provenance', async () => {
    const client = makeClient(
      JSON.stringify({
        instructions: [
          { instruction: 'Commit messages must use feat:, fix: or chore:.' },
          { instruction: 'Do not edit generated files.' },
        ],
      }),
    );

    const analyzer = new AgentsInstructionAnalyzer(client);

    await expect(
      analyzer.analyze({
        repositoryRoot: '/repo',
        source: 'AGENTS.md',
        content: 'Repository rules',
      }),
    ).resolves.toEqual({
      instructions: [
        {
          source: 'AGENTS.md',
          instruction: 'Commit messages must use feat:, fix: or chore:.',
        },
        {
          source: 'AGENTS.md',
          instruction: 'Do not edit generated files.',
        },
      ],
    });

    expect(client.analyze).toHaveBeenCalledTimes(1);

    const [systemPrompt, content] = vi.mocked(client.analyze).mock.calls[0] ?? [];

    expect(systemPrompt).toContain('Extract every operational instruction');
    expect(systemPrompt).toContain('Do not invent rules');
    expect(content).toContain('Repository root: /repo');
    expect(content).toContain('Source: AGENTS.md');
    expect(content).toContain('Repository rules');
  });

  it('accepts an empty instruction set', async () => {
    const analyzer = new AgentsInstructionAnalyzer(makeClient('{"instructions":[]}'));

    await expect(
      analyzer.analyze({
        repositoryRoot: '/repo',
        source: 'AGENTS.md',
        content: 'Nothing operational here.',
      }),
    ).resolves.toEqual({ instructions: [] });
  });

  it('rejects malformed model output so the guidance service can fall back to raw AGENTS.md', async () => {
    const invalid = [
      'not json',
      '{}',
      '{"instructions":"wrong"}',
      '{"instructions":[{}]}',
      '{"instructions":[{"instruction":"   "}]}',
    ];

    for (const response of invalid) {
      const analyzer = new AgentsInstructionAnalyzer(makeClient(response));

      await expect(
        analyzer.analyze({
          repositoryRoot: '/repo',
          source: 'AGENTS.md',
          content: 'Rules',
        }),
      ).rejects.toThrow();
    }
  });

  it('exposes analyzer version and model provenance separately', () => {
    const analyzer = new AgentsInstructionAnalyzer(makeClient('{}'));

    expect(analyzer.version).toBe('1');
    expect(analyzer.identity).toBe('ollama:http://localhost:11434:model');
  });
});

function makeClient(response: string): ModelAnalysisClient & {
  analyze: ReturnType<typeof vi.fn>;
} {
  return {
    identity: 'ollama:http://localhost:11434:model',
    analyze: vi.fn(async () => response),
  };
}
