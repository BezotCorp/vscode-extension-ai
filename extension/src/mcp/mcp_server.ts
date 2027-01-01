import type { McpServerConfig, McpToolInfo } from '.';
import { McpClient } from './mcp_client';
import { RETRY_AFTER_FAILURE_MS } from './mcp_manager_limits';

// One configured server, from its start to its end: starting, running, failed or stopped.
export class McpServer {
  readonly ready: Promise<void>;
  readonly configKey: string;
  private readonly stopping = new AbortController();
  private client: McpClient | undefined;
  private listed: McpToolInfo[] | undefined;
  private failedAt: number | undefined;
  private lastUsed = Date.now();

  // `isStillWanted` is asked once the server answered: trust and settings may have changed while it was starting.
  constructor(
    readonly name: string,
    private readonly config: McpServerConfig,
    private readonly isStillWanted: () => boolean,
    private readonly onFailure: (reason: string) => void,
  ) {
    this.configKey = JSON.stringify(config);
    this.ready = this.start();
  }

  // The running client and its tools, or nothing while the server is not usable.
  get running(): { client: McpClient; tools: McpToolInfo[] } | undefined {
    return this.client && this.listed && !this.client.isClosed
      ? { client: this.client, tools: this.listed }
      : undefined;
  }

  get hasFailed(): boolean {
    return this.failedAt !== undefined;
  }

  get hasExited(): boolean {
    return this.listed !== undefined && this.client?.isClosed === true;
  }

  // A server that just failed is not relaunched at every message.
  get canBeReplaced(): boolean {
    return this.failedAt !== undefined && Date.now() - this.failedAt > RETRY_AFTER_FAILURE_MS;
  }

  idleSince(now: number): number {
    return this.listed === undefined ? 0 : now - this.lastUsed;
  }

  use(): void {
    this.lastUsed = Date.now();
  }

  async refreshTools(): Promise<void> {
    if (!this.client?.hasStaleTools) {
      return;
    }

    try {
      this.listed = await this.client.listTools();
    } catch (error) {
      console.error(`BezotCorp AI: could not refresh the tools of MCP server "${this.name}": ${String(error)}`);
    }
  }

  stop(): void {
    this.stopping.abort();
    this.client?.dispose();
  }

  private async start(): Promise<void> {
    // "/" separates server and tool in permission scopes, "__" in rule names.
    if (this.name.includes('/') || this.name.includes('__') || !this.config.command) {
      this.fail('its name contains "/" or "__", or it has no command');
      return;
    }

    try {
      const client = await McpClient.start(this.config, this.stopping.signal);

      // Kept before anything else is awaited, so that stopping reaches the process.
      this.client = client;

      if (this.stopping.signal.aborted) {
        client.dispose();
        return;
      }

      const tools = await client.listTools();

      if (this.stopping.signal.aborted || !this.isStillWanted()) {
        this.stop();
        return;
      }

      this.listed = tools;
      this.lastUsed = Date.now();
    } catch (error) {
      this.client?.dispose();

      if (!this.stopping.signal.aborted) {
        this.fail(error instanceof Error ? error.message : String(error));
      }
    }
  }

  private fail(reason: string): void {
    this.failedAt = Date.now();
    this.onFailure(reason);
  }
}
