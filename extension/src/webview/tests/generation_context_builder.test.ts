import { beforeEach, describe, expect, it, vi } from 'vitest';

const host = vi.hoisted(() => ({
  analysisClient: undefined as { identity: string } | undefined,
  repository: undefined as unknown,
  analyzer: undefined as unknown,
  storagePath: '',
}));

vi.mock('../../providers/model_analysis_client_factory', () => ({
  createModelAnalysisClient: () => host.analysisClient,
}));

vi.mock('../../context', () => ({
  AgentsInstructionAnalyzer: class {
    constructor(client: unknown) {
      host.analyzer = client;
    }
  },
  RepositoryGuidanceService: class {
    constructor(storagePath: string, analyzer: unknown) {
      host.storagePath = storagePath;
      host.analyzer = analyzer;
    }

    async collect() {
      return host.repository;
    }
  },
  buildAiContext: async (repository: unknown) => ({
    editor: {},
    ...(repository ? { repository } : {}),
  }),
}));

import type { ExtensionConfig } from '../../config/extension_config';
import { GenerationContextBuilder } from '../generation_context_builder';

const config: ExtensionConfig = {
  provider: 'ollama',
  providerUrl: 'http://ollama.test',
  model: 'model',
  autonomyMode: 'confirm',
  contextTokens: 8_192,
  mcpServers: {},
};

describe('GenerationContextBuilder', () => {
  beforeEach(() => {
    host.analysisClient = undefined;
    host.repository = undefined;
    host.analyzer = undefined;
    host.storagePath = '';
  });

  it('builds context without a neural analyzer when the provider has none', async () => {
    host.repository = { root: '/repo' };

    const context = await new GenerationContextBuilder('/storage').build(config);

    expect(host.storagePath).toBe('/storage');
    expect(context.repository).toEqual({ root: '/repo' });
  });

  it('connects the provider analysis client to repository guidance', async () => {
    const client = { identity: 'ollama:http://ollama.test:model' };
    host.analysisClient = client;
    host.repository = { root: '/repo' };

    const context = await new GenerationContextBuilder('/storage').build(config);

    expect(host.analyzer).toBeDefined();
    expect(context.repository).toEqual({ root: '/repo' });
  });
});
