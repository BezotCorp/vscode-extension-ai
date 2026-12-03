import type { ModelAnalysisClient } from '../analysis';
import type { ExtensionConfig } from '../config/extension_config';
import { OllamaAnalysisClient } from './ollama_analysis_client';

export function createModelAnalysisClient(config: ExtensionConfig): ModelAnalysisClient | undefined {
  if (config.provider === 'ollama') {
    return new OllamaAnalysisClient(config);
  }

  return undefined;
}
