import type { ContextFilter } from '../context';
import type { ChatRequest } from './chat_request';
import type { ModelContextMessage } from './model_context_message';
import type { OllamaMessage } from './ollama_message';
import { buildOllamaSystemPrompt } from './ollama_system_prompt';

export function buildOllamaMessages(
  request: ChatRequest,
  withTools: boolean,
  systemLimit: number,
  guide: string,
): OllamaMessage[] {
  return [
    {
      role: 'system',
      content: buildOllamaSystemPrompt(
        request.context,
        request.contextFilter ?? ('all' satisfies ContextFilter),
        guide,
        systemLimit,
      ),
    },
    ...(request.history ?? []).flatMap((message) => historyMessages(message, withTools)),
    {
      role: 'user',
      content: request.message,
    },
  ];
}

function historyMessages(message: ModelContextMessage, withTools: boolean): OllamaMessage[] {
  const hasText = message.content.trim() !== '';
  const closing: OllamaMessage[] = hasText ? [{ role: message.role, content: message.content }] : [];

  // Without tools in this request, earlier tool traffic would be unexplained noise
  // (or rejected by the model).
  if (!withTools || !message.toolRounds?.length) {
    return closing;
  }

  const rounds = message.toolRounds.flatMap((round): OllamaMessage[] => [
    {
      role: 'assistant',
      content: round.content,
      tool_calls: round.calls.map((call) => ({
        function: {
          name: call.name,
          arguments: call.arguments,
        },
      })),
    },
    ...round.calls.map(
      (call): OllamaMessage => ({
        role: 'tool',
        tool_name: call.name,
        content: call.result,
      }),
    ),
  ]);

  return [...rounds, ...closing];
}
