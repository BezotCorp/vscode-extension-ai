import { describe, expect, it } from 'vitest';

import { createModelProvider } from '../model_registry';
import { OllamaModelProvider } from '../ollama_model_provider';
import { StaticModelProvider } from '../static_model_provider';

describe('model providers', () => {
  it('chooses the provider by the configuration', () => {
    const base = {
      providerUrl: 'http://h',
      model: 'm',
      autonomyMode: 'confirm',
      contextTokens: 8_192,
      mcpServers: {},
    } as const;

    expect(createModelProvider({ ...base, provider: 'ollama' })).toBeInstanceOf(OllamaModelProvider);
    expect(createModelProvider({ ...base, provider: 'customBackend' })).toBeInstanceOf(StaticModelProvider);
    expect(createModelProvider({ ...base, provider: 'bezotcorp' })).toBeInstanceOf(StaticModelProvider);
  });
});
