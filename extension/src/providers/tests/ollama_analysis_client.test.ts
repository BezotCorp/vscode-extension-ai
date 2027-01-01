import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { ExtensionConfig } from '../../config/extension_config';
import { OllamaAnalysisClient } from '../ollama_analysis_client';

const config: ExtensionConfig = {
  provider: 'ollama',
  providerUrl: 'http://ollama.test',
  model: 'analysis-model',
  autonomyMode: 'confirm',
  contextTokens: 8_192,
  mcpServers: {},
};

const fetchMock = vi.fn();

describe('OllamaAnalysisClient', () => {
  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal('fetch', fetchMock);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('uses a deterministic JSON-only Ollama request without tools or conversation history', async () => {
    fetchMock.mockResolvedValueOnce(
      new Response(
        JSON.stringify({
          message: {
            content: '{"instructions":[]}',
          },
        }),
      ),
    );

    const client = new OllamaAnalysisClient(config);

    await expect(client.analyze('system', 'source')).resolves.toBe('{"instructions":[]}');

    expect(fetchMock).toHaveBeenCalledTimes(1);

    const [url, options] = fetchMock.mock.calls[0] ?? [];
    const body = JSON.parse(options.body as string);

    expect(String(url)).toBe('http://ollama.test/api/chat');
    expect(options.method).toBe('POST');
    expect(body).toEqual({
      model: 'analysis-model',
      stream: false,
      format: 'json',
      options: {
        temperature: 0,
        num_ctx: 8_192,
      },
      messages: [
        { role: 'system', content: 'system' },
        { role: 'user', content: 'source' },
      ],
    });
    expect(body).not.toHaveProperty('tools');
  });

  it('keeps provider and model identity as provenance', () => {
    expect(new OllamaAnalysisClient(config).identity).toBe('ollama:http://ollama.test:analysis-model');
  });

  it('fails when Ollama refuses the request', async () => {
    fetchMock.mockResolvedValueOnce(new Response('broken', { status: 500 }));

    await expect(new OllamaAnalysisClient(config).analyze('system', 'source')).rejects.toThrow('HTTP 500: broken');
  });

  it('fails when Ollama returns an API error or no analysis', async () => {
    fetchMock
      .mockResolvedValueOnce(new Response(JSON.stringify({ error: 'model failed' })))
      .mockResolvedValueOnce(new Response(JSON.stringify({ message: { content: '   ' } })));

    const client = new OllamaAnalysisClient(config);

    await expect(client.analyze('system', 'source')).rejects.toThrow('model failed');
    await expect(client.analyze('system', 'source')).rejects.toThrow('Analysis model returned no content');
  });
});
