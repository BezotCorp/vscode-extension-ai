import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const host = vi.hoisted(() => ({
  values: {} as Record<string, unknown>,
  updates: [] as { key: string; value: unknown }[],
}));

vi.mock('vscode', () => ({
  ConfigurationTarget: { Global: 1 },
  workspace: {
    getConfiguration: () => ({
      get: (key: string, fallback: unknown) => (key in host.values ? host.values[key] : fallback),
      inspect: () => undefined,
      update: async (key: string, value: unknown) => {
        host.updates.push({ key, value });
        host.values[key] = value;
      },
    }),
  },
}));

import { ModelManager } from '../../../src/models/model_manager';

const fetchMock = vi.fn();

describe('ModelManager', () => {
  beforeEach(() => {
    host.values = { provider: 'ollama', providerUrl: 'http://h:1', model: 'active' };
    host.updates = [];
    fetchMock.mockReset();
    vi.stubGlobal('fetch', fetchMock);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('describes the state with the models of the server', async () => {
    fetchMock.mockResolvedValueOnce(new Response(JSON.stringify({ models: [{ name: 'active' }, { name: 'other' }] })));

    expect(await new ModelManager().getState()).toEqual({
      provider: 'ollama',
      providerUrl: 'http://h:1',
      activeModel: 'active',
      models: [
        { id: 'active', name: 'active', provider: 'ollama' },
        { id: 'other', name: 'other', provider: 'ollama' },
      ],
    });
  });

  it('adds the active model first when the server does not list it', async () => {
    fetchMock.mockResolvedValueOnce(new Response(JSON.stringify({ models: [{ name: 'other' }] })));

    const state = await new ModelManager().getState();

    expect(state.models.map((model) => model.id)).toEqual(['active', 'other']);
  });

  it('still describes the state, with the error, when the server cannot be reached', async () => {
    fetchMock.mockRejectedValueOnce(new Error('connection refused'));

    const state = await new ModelManager().getState();

    expect(state.models).toEqual([{ id: 'active', name: 'active', provider: 'ollama' }]);
    expect(state.error).toContain('connection refused');
  });

  it('changes the active model and returns the new state', async () => {
    fetchMock.mockResolvedValueOnce(new Response(JSON.stringify({ models: [{ name: 'new' }] })));

    const state = await new ModelManager().setActiveModel(' new ');

    expect(host.updates).toEqual([{ key: 'model', value: 'new' }]);
    expect(state.activeModel).toBe('new');
  });

  it('changes the provider and its URL and returns the new state', async () => {
    const state = await new ModelManager().updateProviderSettings('customBackend', 'http://b:2/');

    expect(host.updates).toEqual([
      { key: 'provider', value: 'customBackend' },
      { key: 'providerUrl', value: 'http://b:2' },
    ]);
    expect(state).toMatchObject({ provider: 'customBackend', providerUrl: 'http://b:2' });
  });
});
