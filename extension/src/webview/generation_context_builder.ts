import type { ExtensionConfig } from '../config/extension_config';
import { AgentsInstructionAnalyzer, type AiContext, buildAiContext, RepositoryGuidanceService } from '../context';
import { createModelAnalysisClient } from '../providers/model_analysis_client_factory';

export class GenerationContextBuilder {
  constructor(private readonly storagePath: string) {}

  async build(config: ExtensionConfig, signal?: AbortSignal): Promise<AiContext> {
    const analysisClient = createModelAnalysisClient(config);
    const analyzer = analysisClient ? new AgentsInstructionAnalyzer(analysisClient) : undefined;
    const repository = await new RepositoryGuidanceService(this.storagePath, analyzer).collect(signal);

    return buildAiContext(repository);
  }
}
