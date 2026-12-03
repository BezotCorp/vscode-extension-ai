import { describe, expect, it } from 'vitest';

import type { ExtensionConfig } from '../../config/extension_config';
import { OllamaAnalysisClient } from '../../providers/ollama_analysis_client';
import { createModelAnalysisClient } from '../model_analysis_client_factory';

const base: ExtensionConfig = {
  provider: 'ollama',
  providerUrl: 'http://ollama.test',
  model: 'm',
  autonomyMode: 'confirm',
  contextTokens: 8_192,
  mcpServers: {},
};

describe('createModelAnalysisClient', () => {
  it('provides neural analysis through Ollama', () => {
    expect(createModelAnalysisClient(base)).toBeInstanceOf(OllamaAnalysisClient);
  });

  it('leaves unsupported providers without neural analysis so raw AGENTS.md remains available', () => {
    expect(
      createModelAnalysisClient({
        ...base,
        provider: 'customBackend',
      }),
    ).toBeUndefined();

    expect(
      createModelAnalysisClient({
        ...base,
        provider: 'hosted',
      }),
    ).toBeUndefined();
  });
});
