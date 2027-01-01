import * as http from 'node:http';
import { handleActiveFile } from './active_file_handler';
import { MAX_BRIDGE_PORT_ATTEMPTS, VSCODE_PORT } from './bridge_ports';
import { handleOpenFiles } from './open_files_handler';
import { isLocalProgramRequest } from './request_guard';

export type BridgeServerRuntime = {
  server: http.Server;
  port?: number;
  dispose(): void;
};

export function createBridgeServer(): BridgeServerRuntime {
  const server = http.createServer((req, res) => {
    res.setHeader('Content-Type', 'application/json');
    res.setHeader('X-Content-Type-Options', 'nosniff');
    res.setHeader('Cross-Origin-Resource-Policy', 'same-origin');

    if (!isLocalProgramRequest(req)) {
      res.writeHead(403);
      res.end(JSON.stringify({ error: 'forbidden' }));
      return;
    }

    if (req.method === 'GET' && req.url === '/active-file') {
      handleActiveFile(res);
      return;
    }

    if (req.method === 'GET' && req.url === '/open-files') {
      handleOpenFiles(res);
      return;
    }

    res.writeHead(404);
    res.end(JSON.stringify({ error: 'not found' }));
  });

  const stopped = new AbortController();

  const runtime: BridgeServerRuntime = {
    server,
    port: undefined,
    dispose() {
      // Also covers a start still looking for a port: it is closed as soon as it gets one.
      stopped.abort();

      if (server.listening) {
        server.close();
        server.closeAllConnections();
      }
    },
  };

  void listenOnAvailablePort(server, runtime, stopped.signal, VSCODE_PORT, 0);

  return runtime;
}

function listenOnAvailablePort(
  server: http.Server,
  runtime: BridgeServerRuntime,
  stopped: AbortSignal,
  port: number,
  attempt: number,
): Promise<void> {
  return new Promise((resolve) => {
    const onError = (error: NodeJS.ErrnoException) => {
      server.off('listening', onListening);

      if (stopped.aborted) {
        resolve();
        return;
      }

      if (error.code === 'EADDRINUSE' && attempt + 1 < MAX_BRIDGE_PORT_ATTEMPTS) {
        const nextPort = port + 1;

        console.warn(`BezotCorp AI bridge port ${port} is already in use. Trying ${nextPort}...`);

        void listenOnAvailablePort(server, runtime, stopped, nextPort, attempt + 1).then(resolve);
        return;
      }

      console.error('BezotCorp AI bridge server error:', error);
      resolve();
    };

    const onListening = () => {
      server.off('error', onError);

      if (stopped.aborted) {
        server.close();
        resolve();
        return;
      }

      runtime.port = port;

      console.log(`BezotCorp AI extension bridge listening on http://127.0.0.1:${port}`);

      resolve();
    };

    server.once('error', onError);
    server.once('listening', onListening);
    server.listen(port, '127.0.0.1');
  });
}
