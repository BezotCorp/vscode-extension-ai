import type { ToolRound } from './tool_round';

type Call = ToolRound['calls'][number];

// Only a complete, actually delivered file observation can
// supersede earlier content. Never infer coverage from a SHA alone.
export function compactFileResults(calls: readonly Call[]): string[] {
  const latest = new Map<string, string>();
  const results = calls.map((call) => call.result);

  for (let index = calls.length - 1; index >= 0; index--) {
    const call = calls[index];

    if (call?.observations?.length !== 1) {
      continue;
    }

    const observation = call.observations[0];

    if (!observation || !['read', 'conflict'].includes(observation.origin)) {
      continue;
    }

    let result: Record<string, unknown>;

    try {
      const parsed: unknown = JSON.parse(call.result);

      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
        continue;
      }

      result = parsed as Record<string, unknown>;
    } catch {
      continue;
    }

    if (result.resource !== observation.path || typeof result.content !== 'string') {
      continue;
    }

    const directRead = call.name === 'read_file' && result.status === 'success' && result.operation === 'read_file';

    const conflict =
      call.name === 'update_file' && result.reason === 'file_changed' && result.operation === 'update_file';

    if (!directRead && !conflict) {
      continue;
    }

    const newer = latest.get(observation.path);

    if (newer !== undefined) {
      results[index] = JSON.stringify({
        ...result,
        content:
          'Earlier file content omitted from active context. ' +
          'A later complete observation of this file is available. ' +
          'Use that observation for current work.',
        contextContentSuperseded: true,
      });

      continue;
    }

    if (observation.complete) {
      latest.set(observation.path, observation.sha);
    }
  }

  return results;
}
