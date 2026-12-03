import type { ExtensionConfig } from '../config/extension_config';
import { OllamaAnalysisClient } from '../providers/ollama_analysis_client';
import type { ModelAnalysisClient } from './model_analysis_client';

export function createModelAnalysisClient(config: ExtensionConfig): ModelAnalysisClient | undefined {
  if (config.provider === 'ollama') {
    return new OllamaAnalysisClient(config);
  }

  return undefined;
}
