import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { OllamaModelProvider } from '../ollama_model_provider';

const fetchMock = vi.fn();

describe('model providers', () => {
  beforeEach(() => {
    fetchMock.mockReset();
    vi.stubGlobal('fetch', fetchMock);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('lists the models of an Ollama server sorted by name, whichever field holds the name', async () => {
    fetchMock.mockResolvedValueOnce(
      new Response(JSON.stringify({ models: [{ name: 'zeta' }, { model: 'alpha' }, {}, { name: 'mid', model: 'x' }] })),
    );

    const models = await new OllamaModelProvider('http://h:1').listModels();

    expect(models).toEqual([
      { id: 'alpha', name: 'alpha', provider: 'ollama' },
      { id: 'mid', name: 'mid', provider: 'ollama' },
      { id: 'zeta', name: 'zeta', provider: 'ollama' },
    ]);
    expect(String(fetchMock.mock.calls[0]?.[0])).toBe('http://h:1/api/tags');
  });

  it('lists nothing when the server has no models, and fails when it answers with an error', async () => {
    fetchMock.mockResolvedValueOnce(new Response('{}'));
    expect(await new OllamaModelProvider('http://h:1').listModels()).toEqual([]);

    fetchMock.mockResolvedValueOnce(new Response('', { status: 500 }));
    await expect(new OllamaModelProvider('http://h:1').listModels()).rejects.toThrow('HTTP 500');
  });
});
