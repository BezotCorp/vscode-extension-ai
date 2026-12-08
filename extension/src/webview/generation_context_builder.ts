import type { ExtensionConfig } from '../config/extension_config';
import { AgentsInstructionAnalyzer } from '../context/agents_instruction_analyzer';
import type { AiContext } from '../context/ai_context';
import { buildAiContext } from '../context/context_builder';
import { RepositoryGuidanceCache } from '../context/repository_guidance_cache';
import { RepositoryGuidanceService } from '../context/repository_guidance_service';
import { createModelAnalysisClient } from '../providers/model_analysis_client_factory';

export class GenerationContextBuilder {
  private readonly guidanceCache: RepositoryGuidanceCache;

  constructor(storagePath: string) {
    this.guidanceCache = new RepositoryGuidanceCache(storagePath);
  }

  async build(config: ExtensionConfig, signal?: AbortSignal): Promise<AiContext> {
    const analysisClient = createModelAnalysisClient(config);
    const analyzer = analysisClient ? new AgentsInstructionAnalyzer(analysisClient) : undefined;
    const repository = await new RepositoryGuidanceService(this.guidanceCache, analyzer).collect(signal);

    return buildAiContext(repository);
  }
}
