import type { ModelAnalysisClient } from '../analysis/model_analysis_client';
import type { RepositoryInstruction } from './repository_instruction';
import type { RepositoryInstructionAnalysis } from './repository_instruction_analysis';
import type {
  RepositoryInstructionAnalysisRequest,
  RepositoryInstructionAnalyzer,
} from './repository_instruction_analyzer';

const ANALYZER_VERSION = '1';

const SYSTEM_PROMPT = `You analyze repository instructions for an autonomous coding agent.

Extract every operational instruction that could change a coding decision.

Preserve requirements concerning, when present:
- allowed or forbidden actions;
- source-code architecture and organization;
- file and directory conventions;
- generated files;
- formatting and linting;
- validation and tests;
- Git branches, commits and commit-message conventions;
- release and publication rules;
- tools or commands that must or must not be used;
- security or permission constraints;
- repository-specific development workflow.

Do not summarize away a rule merely because it seems obvious or uncommon.
Do not invent rules.
Do not add general software-engineering advice.
Do not include historical explanation unless that explanation itself changes what the agent must do.

Return JSON only, with exactly this shape:
{
  "instructions": [
    {
      "instruction": "A concise standalone operational instruction."
    }
  ]
}

If there are no operational instructions, return:
{"instructions":[]}`;

export class AgentsInstructionAnalyzer implements RepositoryInstructionAnalyzer {
  readonly version = ANALYZER_VERSION;
  readonly identity: string;

  constructor(private readonly client: ModelAnalysisClient) {
    this.identity = client.identity;
  }

  async analyze(
    request: RepositoryInstructionAnalysisRequest,
    signal?: AbortSignal,
  ): Promise<RepositoryInstructionAnalysis> {
    const response = await this.client.analyze(
      SYSTEM_PROMPT,
      `Repository root: ${request.repositoryRoot}
Source: ${request.source}

${request.content}`,
      signal,
    );

    return parseAnalysis(response);
  }
}

function parseAnalysis(response: string): RepositoryInstructionAnalysis {
  const parsed = JSON.parse(response) as unknown;

  if (!parsed || typeof parsed !== 'object') {
    throw new Error('Repository instruction analysis is not an object');
  }

  const candidate = parsed as { instructions?: unknown };

  if (!Array.isArray(candidate.instructions)) {
    throw new Error('Repository instruction analysis has no instructions array');
  }

  const instructions: RepositoryInstruction[] = [];

  for (const value of candidate.instructions) {
    if (!value || typeof value !== 'object') {
      throw new Error('Repository instruction analysis contains an invalid instruction');
    }

    const instruction = (value as { instruction?: unknown }).instruction;

    if (typeof instruction !== 'string' || instruction.trim().length === 0) {
      throw new Error('Repository instruction analysis contains an empty instruction');
    }

    instructions.push({
      source: 'AGENTS.md',
      instruction: instruction.trim(),
    });
  }

  return { instructions };
}
