import { beforeEach, describe, expect, it, vi } from 'vitest';

const host = vi.hoisted(() => ({
  analysisClient: undefined as { identity: string } | undefined,
  repository: undefined as unknown,
  analyzers: [] as unknown[],
  caches: [] as unknown[],
  services: [] as { cache: unknown; analyzer: unknown }[],
  storagePaths: [] as string[],
}));

vi.mock('../../providers/model_analysis_client_factory', () => ({
  createModelAnalysisClient: () => host.analysisClient,
}));

vi.mock('../../context/agents_instruction_analyzer', () => ({
  AgentsInstructionAnalyzer: class {
    constructor(client: unknown) {
      host.analyzers.push(client);
    }
  },
}));

vi.mock('../../context/repository_guidance_cache', () => ({
  RepositoryGuidanceCache: class {
    constructor(storagePath: string) {
      host.storagePaths.push(storagePath);
      host.caches.push(this);
    }
  },
}));

vi.mock('../../context/repository_guidance_service', () => ({
  RepositoryGuidanceService: class {
    constructor(cache: unknown, analyzer: unknown) {
      host.services.push({ cache, analyzer });
    }

    async collect() {
      return host.repository;
    }
  },
}));

vi.mock('../../context/context_builder', () => ({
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
    host.analyzers = [];
    host.caches = [];
    host.services = [];
    host.storagePaths = [];
  });

  it('builds context without a neural analyzer when the provider has none', async () => {
    host.repository = { root: '/repo' };

    const context = await new GenerationContextBuilder('/storage').build(config);

    expect(host.storagePaths).toEqual(['/storage']);
    expect(host.services).toHaveLength(1);
    expect(host.services[0]?.analyzer).toBeUndefined();
    expect(context.repository).toEqual({ root: '/repo' });
  });

  it('connects the current provider analysis client to repository guidance', async () => {
    const client = { identity: 'ollama:http://ollama.test:model' };

    host.analysisClient = client;
    host.repository = { root: '/repo' };

    const context = await new GenerationContextBuilder('/storage').build(config);

    expect(host.analyzers).toEqual([client]);
    expect(host.services).toHaveLength(1);
    expect(host.services[0]?.analyzer).toBeDefined();
    expect(context.repository).toEqual({ root: '/repo' });
  });

  it('reuses one guidance cache across generations', async () => {
    const builder = new GenerationContextBuilder('/storage');

    await builder.build(config);
    await builder.build(config);

    expect(host.caches).toHaveLength(1);
    expect(host.services).toHaveLength(2);
    expect(host.services[0]?.cache).toBe(host.caches[0]);
    expect(host.services[1]?.cache).toBe(host.caches[0]);
  });

  it('rebuilds the analyzer for the current model while keeping the cache stable', async () => {
    const builder = new GenerationContextBuilder('/storage');

    host.analysisClient = { identity: 'ollama:http://ollama.test:model-a' };
    await builder.build(config);

    host.analysisClient = { identity: 'ollama:http://ollama.test:model-b' };
    await builder.build({ ...config, model: 'model-b' });

    expect(host.caches).toHaveLength(1);
    expect(host.analyzers).toEqual([
      { identity: 'ollama:http://ollama.test:model-a' },
      { identity: 'ollama:http://ollama.test:model-b' },
    ]);
  });
});
