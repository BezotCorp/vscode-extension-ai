import { beforeEach, describe, expect, it, vi } from 'vitest';

const host = vi.hoisted(() => ({
  config: { provider: 'ollama', providerUrl: 'http://h:1' },
  health: { status: 'connected', providerUrl: 'http://h:1', text: 'is up' },
  created: [] as unknown[],
}));

vi.mock('../../i18n', () => ({
  t: (key: string, params?: Record<string, unknown>) => (params ? `${key}:${JSON.stringify(params)}` : key),
}));
vi.mock('../../config/extension_config', () => ({ getExtensionConfig: () => host.config }));
vi.mock('../../providers/provider_factory', () => ({
  createProvider: (config: unknown) => {
    host.created.push(config);

    return { health: async () => host.health };
  },
}));

import type { ModelManager } from '../../models/model_manager';
import { sendModelState, testConnection } from '../model_state_presenter';

const view = () => ({ webview: { postMessage: vi.fn() } });
const posted = (webview: ReturnType<typeof view>) => webview.webview.postMessage.mock.calls.map((call) => call[0]);

describe('model state presenter', () => {
  beforeEach(() => {
    host.created = [];
    host.health = { status: 'connected', providerUrl: 'http://h:1', text: 'is up' };
  });

  it('sends the state of the models', async () => {
    const webview = view();
    const state = { provider: 'ollama', providerUrl: 'http://h:1', activeModel: 'm', models: [] };

    await sendModelState(webview as never, { getState: async () => state } as unknown as ModelManager);

    expect(posted(webview)).toEqual([{ type: 'modelState', ...state }]);
  });

  it('tells that it is connecting, then what the provider answered', async () => {
    const webview = view();

    await testConnection(webview as never);

    expect(posted(webview)).toEqual([
      {
        type: 'backendStatus',
        status: 'connecting',
        backendUrl: 'http://h:1',
        text: 'status.connecting:{"provider":"ollama"}',
      },
      { type: 'backendStatus', status: 'connected', backendUrl: 'http://h:1', text: 'is up' },
    ]);
    expect(host.created).toEqual([host.config]);
  });

  it('shows a provider that is not reachable', async () => {
    host.health = { status: 'disconnected', providerUrl: 'http://h:1', text: 'refused' };

    const webview = view();

    await testConnection(webview as never);

    expect(posted(webview)[1]).toMatchObject({ status: 'disconnected', text: 'refused' });
  });
});
