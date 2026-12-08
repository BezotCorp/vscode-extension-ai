import { describe, expect, it } from 'vitest';

import type { ExtensionConfig } from '../../config/extension_config';
import { createModelAnalysisClient } from '../model_analysis_client_factory';
import { OllamaAnalysisClient } from '../ollama_analysis_client';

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

  it('does not pretend unsupported providers have a neural analysis backend', () => {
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
