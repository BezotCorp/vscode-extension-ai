export interface ModelAnalysisClient {
  readonly identity: string;

  analyze(systemPrompt: string, content: string, signal?: AbortSignal): Promise<string>;
}
