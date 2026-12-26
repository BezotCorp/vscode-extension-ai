import type { ModelAnalysisClient } from '../analysis/model_analysis_client';
import type { ExtensionConfig } from '../config/extension_config';
import type { OllamaResponse } from './ollama_response';

const ANALYSIS_TIMEOUT_MS = 60_000;

export class OllamaAnalysisClient implements ModelAnalysisClient {
  readonly identity: string;

  constructor(private readonly config: ExtensionConfig) {
    this.identity = `ollama:${config.providerUrl}:${config.model}`;
  }

  async analyze(systemPrompt: string, content: string, signal?: AbortSignal): Promise<string> {
    const timeout = AbortSignal.timeout(ANALYSIS_TIMEOUT_MS);
    const combinedSignal = signal ? AbortSignal.any([signal, timeout]) : timeout;

    const response = await fetch(`${this.config.providerUrl}/api/chat`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      signal: combinedSignal,
      body: JSON.stringify({
        model: this.config.model,
        stream: false,
        format: 'json',
        options: {
          temperature: 0,
          num_ctx: this.config.contextTokens,
        },
        messages: [
          {
            role: 'system',
            content: systemPrompt,
          },
          {
            role: 'user',
            content,
          },
        ],
      }),
    });

    if (!response.ok) {
      const errorText = await response.text().catch(() => '');

      throw new Error(`HTTP ${response.status}${errorText ? `: ${errorText.slice(0, 300)}` : ''}`);
    }

    const data = (await response.json()) as OllamaResponse;

    if (data.error) {
      throw new Error(data.error);
    }

    const result = data.message?.content?.trim();

    if (!result) {
      throw new Error('Analysis model returned no content');
    }

    return result;
  }
}
