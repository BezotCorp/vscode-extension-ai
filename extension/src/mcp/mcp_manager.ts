import * as vscode from 'vscode';
import { t } from '../i18n';
import type { SecurityService, Tool } from '../tools';
import type { McpServerConfig, McpToolDescriptor } from '.';
import { IDLE_CHECK_MS, IDLE_STOP_MS, STARTUP_WAIT_MS } from './mcp_manager_limits';
import { McpServer } from './mcp_server';
import { McpTool, mcpToolId } from './mcp_tool';

export class McpManager {
  private readonly servers = new Map<string, McpServer>();
  private idleTimer: NodeJS.Timeout | undefined;
  private deactivated = false;

  constructor(private readonly getServerConfigs: () => Record<string, McpServerConfig>) {}

  // Starts configured servers on demand, discovers their tools and wraps them as permission-checked tools.
  async createTools(accessGuard: SecurityService, signal?: AbortSignal): Promise<Tool[]> {
    if (!(await this.ensureServers(signal))) {
      return [];
    }

    const usedIds = new Set<string>();

    return [...this.servers.values()].flatMap((server) => {
      const running = server.running;

      if (!running) {
        return [];
      }

      server.use();

      return running.tools.map((info) => {
        const id = uniqueId(mcpToolId(server.name, info.name), usedIds);

        return new McpTool(server.name, info, running.client, accessGuard, id);
      });
    });
  }

  // The tools of the configured servers, for the permission manager.
  async describeTools(signal?: AbortSignal): Promise<McpToolDescriptor[]> {
    if (!(await this.ensureServers(signal))) {
      return [];
    }

    return [...this.servers.values()].flatMap(({ name: server, running }) =>
      (running?.tools ?? []).map((info) => ({
        permissionKey: `mcp__${server}__${info.name}`,
        server,
        name: info.name,
        description: (info.description ?? info.name).slice(0, 300),
      })),
    );
  }

  // Starts the configured servers that are not running. False when the workspace is not trusted: servers are
  // programs from the user's settings, but they would run with the folder's files and cwd.
  private async ensureServers(signal?: AbortSignal): Promise<boolean> {
    if (this.deactivated) {
      return false;
    }

    if (!vscode.workspace.isTrusted) {
      this.dispose();
      return false;
    }

    const configs = this.getServerConfigs();

    this.sync(configs);

    for (const [name, config] of Object.entries(configs)) {
      const known = this.servers.get(name);

      if (!known || known.canBeReplaced) {
        this.servers.set(name, this.startServer(name, config, known));
      }
    }

    await waitFor(
      [...this.servers.values()].map((server) => server.ready),
      STARTUP_WAIT_MS,
      signal,
    );
    await Promise.all([...this.servers.values()].map((server) => server.refreshTools()));

    this.watchIdleServers();

    return !this.deactivated && vscode.workspace.isTrusted;
  }

  // Stops servers that were removed, changed or have exited. Called before each use and when settings change.
  sync(configs: Record<string, McpServerConfig> = this.getServerConfigs()): void {
    for (const [name, server] of [...this.servers.entries()]) {
      const config = configs[name];

      if (!config || server.hasExited || JSON.stringify(config) !== server.configKey) {
        this.remove(name, server);
      }
    }
  }

  // Stops every server, including those still starting. Failures are remembered, so they are not repeated at once.
  dispose(): void {
    if (this.idleTimer) {
      clearInterval(this.idleTimer);
      this.idleTimer = undefined;
    }

    for (const [name, server] of [...this.servers.entries()]) {
      if (!server.hasFailed) {
        this.remove(name, server);
      }
    }
  }

  // The end of the extension: nothing is started afterwards.
  deactivate(): void {
    this.deactivated = true;
    this.dispose();
  }

  private remove(name: string, server: McpServer): void {
    server.stop();
    this.servers.delete(name);
  }

  private watchIdleServers(): void {
    if (this.idleTimer || this.servers.size === 0 || this.deactivated) {
      return;
    }

    this.idleTimer = setInterval(() => {
      const now = Date.now();

      for (const [name, server] of [...this.servers.entries()]) {
        if (server.idleSince(now) > IDLE_STOP_MS) {
          this.remove(name, server);
        }
      }

      if ([...this.servers.values()].every((server) => server.hasFailed) && this.idleTimer) {
        clearInterval(this.idleTimer);
        this.idleTimer = undefined;
      }
    }, IDLE_CHECK_MS);
    this.idleTimer.unref();
  }

  private startServer(name: string, config: McpServerConfig, previous: McpServer | undefined): McpServer {
    const configKey = JSON.stringify(config);
    const repeated = previous?.configKey === configKey;

    return new McpServer(
      name,
      config,
      () => vscode.workspace.isTrusted && JSON.stringify(this.getServerConfigs()[name]) === configKey,
      (reason) => {
        console.error(`BezotCorp AI: MCP server "${name}" failed to start: ${reason}`);

        if (!repeated) {
          void vscode.window.showWarningMessage(t('notify.mcpFailed', { name, reason }));
        }
      },
    );
  }
}

// Resolves when the promises settle, the delay passes, or the signal aborts, whichever comes first.
function waitFor(promises: Promise<void>[], delayMs: number, signal?: AbortSignal): Promise<void> {
  if (promises.length === 0) {
    return Promise.resolve();
  }

  return new Promise((resolve) => {
    const timer = setTimeout(done, delayMs);
    const onAbort = () => done();

    function done(): void {
      clearTimeout(timer);
      signal?.removeEventListener('abort', onAbort);
      resolve();
    }

    signal?.addEventListener('abort', onAbort, { once: true });
    void Promise.allSettled(promises).then(done);
  });
}

// Sanitizing and shortening names can make two different tools share an id, and the registry would keep only one.
function uniqueId(id: string, used: Set<string>): string {
  let candidate = id;

  for (let attempt = 2; used.has(candidate); attempt++) {
    const suffix = `_${attempt}`;

    candidate = `${id.slice(0, 64 - suffix.length)}${suffix}`;
  }

  used.add(candidate);

  return candidate;
}
