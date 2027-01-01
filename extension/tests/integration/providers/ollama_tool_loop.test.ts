import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../support/fake_vscode')).fakeVscode);
vi.mock('../../../src/i18n', () => ({
  t: (key: string, params?: Record<string, unknown>) => (params ? `${key}:${JSON.stringify(params)}` : key),
}));

import type { ExtensionConfig } from '../../../src/config/extension_config';
import type { ChatRequest } from '../../../src/providers/chat_request';
import type { ChatStreamHandler } from '../../../src/providers/chat_stream_handler';
import { CAPABILITY_GUIDE, NO_TOOLS_GUIDE } from '../../../src/providers/ollama_prompt_guides';
import { OllamaProvider } from '../../../src/providers/ollama_provider';
import type { Tool } from '../../../src/tools/tool';
import { ToolRegistry } from '../../../src/tools/tool_registry';
import { toolSuccess } from '../../../src/tools/tool_result';

const fetchMock = vi.fn();
let counter = 0;

// Each test gets its own model, since what the provider learns about a model is shared by every instance.
function makeConfig(overrides: Partial<ExtensionConfig> = {}): ExtensionConfig {
  counter++;

  return {
    provider: 'ollama',
    providerUrl: `http://ollama.test:${11_000 + counter}`,
    model: `model-${counter}`,
    autonomyMode: 'confirm',
    contextTokens: 8_192,
    mcpServers: {},
    ...overrides,
  };
}

const request = (overrides: Partial<ChatRequest> = {}): ChatRequest => ({
  message: 'hello',
  context: { editor: {} },
  ...overrides,
});

function ndjson(...lines: object[]): Response {
  return new Response(lines.map((line) => `${JSON.stringify(line)}\n`).join(''));
}

function recorder() {
  const events: string[] = [];
  const handler: ChatStreamHandler = {
    onStart: () => events.push('start'),
    onChunk: (chunk) => events.push(`chunk:${chunk}`),
    onToolCall: (call) => events.push(`call:${call.name}`),
    onToolResult: (call, result) => events.push(`result:${call.name}:${result.status}`),
    onToolRound: (round) => events.push(`round:${round.calls.length}`),
    onNotice: (text) => events.push(`notice:${text.trim()}`),
    onEnd: () => events.push('end'),
  };

  return { events, handler };
}

const body = (call: number) => JSON.parse(fetchMock.mock.calls[call]?.[1].body as string);
const readTool: Tool = {
  id: 'read_file',
  name: 'Read File',
  description: 'reads',
  parameters: { type: 'object', properties: { path: { type: 'string' } }, required: ['path'] },
  readOnlyCompatible: true,
  permissionDefault: 'allow',
  execute: async (input) => toolSuccess('read_file', (input as { path: string }).path, { content: 'file text' }),
};

function registry(): ToolRegistry {
  const tools = new ToolRegistry();

  tools.register(readTool);

  return tools;
}

describe('OllamaProvider', () => {
  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal('fetch', fetchMock);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  describe('streamChat with tools', () => {
    beforeEach(() => fetchMock.mockResolvedValueOnce(new Response('', { status: 404 })));

    it('offers the tools and the capability guide, including the tools that are not available', async () => {
      fetchMock.mockResolvedValueOnce(ndjson({ message: { content: 'ok' } }, { done: true }));

      const tools = registry();

      tools.markUnavailable({ ...readTool, id: 'update_file', name: 'Update File' }, 'read-only');

      await new OllamaProvider(makeConfig()).streamChat(request({ tools }), recorder().handler);

      expect(body(1).tools).toEqual([
        { type: 'function', function: { name: 'read_file', description: 'reads', parameters: readTool.parameters } },
      ]);
      expect(body(1).messages[0].content).toContain(CAPABILITY_GUIDE);
      expect(body(1).messages[0].content).toContain('Not available right now: update_file (read-only).');
    });

    it('runs the tools the model asks for and sends their results back, until it answers', async () => {
      fetchMock
        .mockResolvedValueOnce(
          ndjson(
            { message: { content: 'Let me look. ' } },
            { message: { tool_calls: [{ function: { name: 'read_file', arguments: { path: 'a.ts' } } }] } },
            { done: true },
          ),
        )
        .mockResolvedValueOnce(ndjson({ message: { content: 'It says: file text' } }, { done: true }));

      const { events, handler } = recorder();

      await new OllamaProvider(makeConfig()).streamChat(request({ tools: registry() }), handler);

      expect(events).toEqual([
        'start',
        'chunk:Let me look. ',
        'call:read_file',
        'result:read_file:success',
        'round:1',
        'chunk:It says: file text',
        'end',
      ]);

      const second = body(2).messages;

      expect(second.at(-2)).toEqual({
        role: 'assistant',
        content: 'Let me look. ',
        tool_calls: [{ function: { name: 'read_file', arguments: { path: 'a.ts' } } }],
      });
      expect(second.at(-1)).toMatchObject({ role: 'tool', tool_name: 'read_file' });
      expect(JSON.parse(second.at(-1).content)).toMatchObject({ status: 'success', content: 'file text' });
    });

    it('reads the arguments of a call that the model sent as a JSON string, and keeps one that is not JSON', async () => {
      const seen: unknown[] = [];
      const tools = new ToolRegistry();

      tools.register({
        ...readTool,
        parameters: { type: 'object', properties: {} },
        execute: async (input) => {
          seen.push(input);

          return toolSuccess('read_file', undefined);
        },
      });
      fetchMock
        .mockResolvedValueOnce(
          ndjson(
            {
              message: {
                tool_calls: [
                  { function: { name: 'read_file', arguments: '{"path":"x"}' } },
                  { function: { name: 'read_file', arguments: undefined } },
                ],
              },
            },
            { done: true },
          ),
        )
        .mockResolvedValueOnce(ndjson({ done: true }));

      await new OllamaProvider(makeConfig()).streamChat(request({ tools }), recorder().handler);

      expect(seen).toEqual([{ path: 'x' }, {}]);
    });

    it('replays earlier tool traffic to a model that gets tools, then what was said', async () => {
      fetchMock.mockResolvedValueOnce(ndjson({ done: true }));

      await new OllamaProvider(makeConfig()).streamChat(
        request({
          tools: registry(),
          history: [
            {
              role: 'assistant',
              content: 'closing answer',
              toolRounds: [
                {
                  content: 'working',
                  calls: [{ name: 'read_file', arguments: { path: 'a' }, result: '{"status":"success"}' }],
                },
              ],
            },
            { role: 'assistant', content: '   ', toolRounds: [{ content: '', calls: [] }] },
          ],
        }),
        recorder().handler,
      );

      expect(body(1).messages.slice(1, -1)).toEqual([
        {
          role: 'assistant',
          content: 'working',
          tool_calls: [{ function: { name: 'read_file', arguments: { path: 'a' } } }],
        },
        { role: 'tool', tool_name: 'read_file', content: '{"status":"success"}' },
        { role: 'assistant', content: 'closing answer' },
        { role: 'assistant', content: '', tool_calls: [] },
      ]);
    });

    it('does not send the file observations the tools made to the model', async () => {
      fetchMock.mockResolvedValueOnce(ndjson({ done: true }));

      await new OllamaProvider(makeConfig()).streamChat(
        request({
          tools: registry(),
          history: [
            {
              role: 'assistant',
              content: 'x',
              toolRounds: [
                {
                  content: '',
                  calls: [
                    {
                      name: 'read_file',
                      arguments: {},
                      result: 'r',
                      observations: [{ path: '/a', sha: 'a'.repeat(64), complete: true, origin: 'read' }],
                    },
                  ],
                },
              ],
            },
          ],
        }),
        recorder().handler,
      );

      expect(JSON.stringify(body(1))).not.toContain('a'.repeat(64));
    });

    it('answers without tools once the model says it does not support them, and remembers it', async () => {
      const config = makeConfig();

      fetchMock
        .mockResolvedValueOnce(new Response('registry.ollama.ai/x does not support tools', { status: 400 }))
        .mockResolvedValueOnce(ndjson({ message: { content: 'no tools here' } }, { done: true }))
        .mockResolvedValueOnce(ndjson({ message: { content: 'again' } }, { done: true }));

      const first = recorder();

      await new OllamaProvider(config).streamChat(request({ tools: registry() }), first.handler);

      expect(first.events).toEqual([
        'start',
        `notice:chat.notice.noTools:{"model":"${config.model}"}`,
        'chunk:no tools here',
        'end',
      ]);
      expect(body(1).tools).toBeDefined();
      expect(body(2).tools).toBeUndefined();

      await new OllamaProvider(config).streamChat(request({ tools: registry() }), recorder().handler);

      expect(body(3).tools).toBeUndefined();
      expect(body(3).messages[0].content).toContain(NO_TOOLS_GUIDE);
    });

    it('does not take another error for a lack of tool support', async () => {
      fetchMock.mockResolvedValueOnce(new Response('bad request', { status: 400 }));

      await expect(
        new OllamaProvider(makeConfig()).streamChat(request({ tools: registry() }), recorder().handler),
      ).rejects.toThrow('HTTP 400: bad request');
    });
  });
});
