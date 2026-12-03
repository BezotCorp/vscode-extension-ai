import type { Tool } from '../../tool';
import type { ToolAccessGuard } from '../../tool_access_guard';
import type { ToolExecutionContext } from '../../tool_execution_context';
import type { ToolExecutionResult } from '../../tool_execution_result';
import { readStringArg } from '../../tool_input';
import type { ToolParametersSchema } from '../../tool_parameters_schema';
import { toolFailure, toolSuccess } from '../../tool_result';
import type { ManagedProcess } from './managed_process';
import { processManager } from './process_manager';

type ProcessOperation = 'list_processes' | 'get_process_status' | 'read_process_output' | 'stop_process';

const DESCRIPTIONS: Record<ProcessOperation, string> = {
  list_processes: 'Lists the processes started by the extension, including completed processes.',
  get_process_status: 'Returns the current state and available exit information for a managed process.',
  read_process_output: 'Returns the bounded stdout and stderr collected from a managed process.',
  stop_process: 'Stops a managed process and waits for its execution to finish.',
};

function describe(entry: ManagedProcess) {
  return {
    processId: entry.id,
    executable: entry.executable,
    args: entry.args,
    cwd: entry.cwd,
    state: entry.state,
    startedAt: entry.startedAt,
    exitCode: entry.result?.exitCode,
    terminatedBySignal: entry.result?.terminatedBySignal,
    timedOut: entry.result?.timedOut,
    aborted: entry.result?.aborted,
    outputTruncated: entry.stdout.truncated || entry.stderr.truncated,
  };
}

export class ProcessControlTool implements Tool {
  readonly name: string;
  readonly description: string;
  readonly permissionDefault: 'allow' | 'ask';
  readonly readOnlyCompatible: boolean;
  readonly requiresTrust = true;
  readonly parameters: ToolParametersSchema;

  constructor(
    readonly id: ProcessOperation,
    private readonly accessGuard: ToolAccessGuard,
  ) {
    this.name = id;
    this.description = DESCRIPTIONS[id];
    this.readOnlyCompatible = id !== 'stop_process';
    this.permissionDefault = this.readOnlyCompatible ? 'allow' : 'ask';

    this.parameters =
      id === 'list_processes'
        ? { type: 'object', properties: {} }
        : {
            type: 'object',
            properties: {
              process_id: {
                type: 'string',
                description: 'Process ID returned by start_process or list_processes.',
              },
            },
            required: ['process_id'],
          };
  }

  async execute(input: unknown, context?: ToolExecutionContext): Promise<ToolExecutionResult> {
    const processId = readStringArg(input, 'process_id');
    const entry = processId ? processManager.get(processId) : undefined;

    if (this.id !== 'list_processes' && !entry) {
      return toolFailure('error', this.id, processId, {
        reason: 'unknown_process',
        message: 'No managed process has this ID. Use list_processes.',
        executed: false,
        retryable: true,
      });
    }

    await this.accessGuard.authorize(
      {
        tool: this,
        action: this.id,
        resources: [],
        effects: [`process:${this.id}:${processId ?? 'all'}`],
        warning: entry ? JSON.stringify(describe(entry)) : undefined,
      },
      context?.signal,
    );

    if (context?.signal?.aborted) {
      return toolFailure('cancelled', this.id, processId, {
        reason: 'cancelled_by_user',
        message: 'The operation was cancelled.',
        executed: false,
        retryable: true,
      });
    }

    if (this.id === 'list_processes') {
      return toolSuccess(this.id, undefined, {
        details: { processes: processManager.list().map(describe) },
      });
    }

    if (!entry) {
      return toolFailure('error', this.id, processId, {
        reason: 'unknown_process',
        message: 'Process not found.',
        executed: false,
        retryable: true,
      });
    }

    if (this.id === 'stop_process') {
      await processManager.stop(entry.id);
    }

    const content =
      this.id === 'read_process_output'
        ? [entry.stdout.toString(), entry.stderr.toString() ? `[stderr]\n${entry.stderr.toString()}` : '']
            .filter(Boolean)
            .join('\n')
        : undefined;

    return toolSuccess(this.id, entry.id, {
      content,
      details: describe(entry),
    });
  }
}
