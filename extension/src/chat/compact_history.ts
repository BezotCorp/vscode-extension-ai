import type { ModelContextMessage } from '../providers/model_context_message';
import { compactFileResults } from '../tools/compact_file_results';

export function compactHistory(history: readonly ModelContextMessage[]): ModelContextMessage[] {
  const calls = history.flatMap((message) => (message.toolRounds ?? []).flatMap((round) => round.calls));
  const results = compactFileResults(calls);
  let index = 0;

  return history.map((message) => ({
    ...message,
    ...(message.toolRounds && {
      toolRounds: message.toolRounds.map((round) => ({
        ...round,
        calls: round.calls.map((call) => {
          const result = results[index++] ?? call.result;

          return {
            name: call.name,
            arguments: call.arguments,
            result,
          };
        }),
      })),
    }),
  }));
}
