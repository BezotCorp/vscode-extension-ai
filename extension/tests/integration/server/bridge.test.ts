import * as fs from 'node:fs/promises';
import * as http from 'node:http';
import * as net from 'node:net';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { prepareTestEnvironment } from '../../support/test_environment';

const host = vi.hoisted(() => ({
  editor: undefined as unknown,
  documents: [] as unknown[],
  protectedPaths: [] as string[],
}));

vi.mock('vscode', () => ({
  Uri: { parse: () => undefined },
  window: {
    get activeTextEditor() {
      return host.editor;
    },
  },
  workspace: {
    get textDocuments() {
      return host.documents;
    },
    get workspaceFolders() {
      return undefined;
    },
    getConfiguration: () => ({ inspect: () => ({ globalValue: host.protectedPaths }) }),
  },
}));

import { VSCODE_PORT } from '../../../src/server/bridge_ports';
import { createBridgeServer } from '../../../src/server/bridge_server';

type Reply = { status: number; body: unknown; contentType?: string };

function request(
  port: number,
  urlPath: string,
  headers: http.OutgoingHttpHeaders = {},
  method = 'GET',
): Promise<Reply> {
  return new Promise((resolve, reject) => {
    const req = http.request({ host: '127.0.0.1', port, path: urlPath, method, headers }, (res) => {
      let text = '';

      res.on('data', (chunk) => {
        text += chunk;
      });
      res.on('end', () =>
        resolve({ status: res.statusCode ?? 0, body: JSON.parse(text), contentType: res.headers['content-type'] }),
      );
    });

    req.on('error', reject);
    req.end();
  });
}

async function listening(runtime: ReturnType<typeof createBridgeServer>): Promise<number> {
  for (let attempt = 0; attempt < 100 && runtime.port === undefined; attempt++) {
    await new Promise((resolve) => setTimeout(resolve, 20));
  }

  if (runtime.port === undefined) {
    throw new Error('the bridge did not start');
  }

  return runtime.port;
}

const document = (fsPath: string, text: string, extra: object = {}) => ({
  uri: { scheme: 'file', fsPath },
  isUntitled: false,
  getText: () => text,
  ...extra,
});

describe('the bridge server', () => {
  let runtime: ReturnType<typeof createBridgeServer>;
  let port: number;

  beforeEach(async () => {
    host.editor = undefined;
    host.documents = [];
    host.protectedPaths = [];
    vi.spyOn(console, 'log').mockImplementation(() => undefined);
    vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    runtime = createBridgeServer();
    port = await listening(runtime);
  });

  afterEach(() => {
    runtime.dispose();
    vi.restoreAllMocks();
  });

  it('listens on the loopback address, from the first free port', () => {
    expect(port).toBeGreaterThanOrEqual(VSCODE_PORT);
    expect((runtime.server.address() as net.AddressInfo).address).toBe('127.0.0.1');
  });

  it('answers in JSON', async () => {
    expect((await request(port, '/nothing')).contentType).toBe('application/json');
  });

  it('refuses a request that does not come from a program on this machine, for any route', async () => {
    for (const urlPath of ['/active-file', '/open-files', '/nothing']) {
      expect(await request(port, urlPath, { origin: 'https://evil.example' })).toMatchObject({
        status: 403,
        body: { error: 'forbidden' },
      });
      expect(await request(port, urlPath, { host: 'evil.example' })).toMatchObject({ status: 403 });
    }
  });

  it('refuses a request sent by a page, whatever its site', async () => {
    expect(await request(port, '/open-files', { 'sec-fetch-site': 'same-origin' })).toMatchObject({ status: 403 });
    expect(await request(port, '/open-files', { 'sec-fetch-site': 'none' })).toMatchObject({ status: 200 });
  });

  it('never listens when it is disposed while still starting', async () => {
    const late = createBridgeServer();

    late.dispose();
    await new Promise((resolve) => setTimeout(resolve, 200));

    expect(late.server.listening).toBe(false);
    expect(late.port).toBeUndefined();
  });

  it('does not know any other route or method', async () => {
    expect(await request(port, '/nothing')).toMatchObject({ status: 404, body: { error: 'not found' } });
    expect(await request(port, '/active-file', {}, 'POST')).toMatchObject({ status: 404 });
    expect(await request(port, '/active-file?x=1')).toMatchObject({ status: 404 });
  });

  describe('/active-file', () => {
    it('says when there is no active file', async () => {
      expect(await request(port, '/active-file')).toMatchObject({ status: 404, body: { error: 'no active file' } });
    });

    it('does not share an untitled document, like the list of open files', async () => {
      host.editor = { document: document('/w/untitled', 'draft', { isUntitled: true }) };

      expect(await request(port, '/active-file')).toMatchObject({ status: 404 });
    });

    it('returns the path and the content of the active file', async () => {
      host.editor = { document: document('/w/a.ts', 'const a = 1;') };

      expect(await request(port, '/active-file')).toMatchObject({
        status: 200,
        body: { path: '/w/a.ts', content: 'const a = 1;' },
      });
    });

    it('does not return the content of a protected file, and says why', async () => {
      host.editor = { document: document('/w/.env', 'SECRET=1') };

      const reply = await request(port, '/active-file');

      expect(reply.status).toBe(403);
      expect(reply.body).toEqual({ error: 'this file is a protected resource', path: '/w/.env', protected: true });
    });
  });

  describe('/open-files', () => {
    it('returns the local files that are open, with their content, and only the path of a protected one', async () => {
      host.documents = [
        document('/w/a.ts', 'a'),
        document('/w/.env', 'SECRET=1'),
        document('/w/untitled', 'x', { isUntitled: true }),
        { ...document('/remote/b.ts', 'b'), uri: { scheme: 'vscode-vfs', fsPath: '/remote/b.ts' } },
      ];

      expect(await request(port, '/open-files')).toMatchObject({
        status: 200,
        body: {
          files: [
            { path: '/w/a.ts', content: 'a' },
            { path: '/w/.env', protected: true },
          ],
        },
      });
    });

    it('returns an empty list when nothing is open', async () => {
      expect((await request(port, '/open-files')).body).toEqual({ files: [] });
    });
  });

  it('withholds a protected buffer through both routes after the human opens a directory alias', async () => {
    const systemEnvironment = await prepareTestEnvironment('filesystem', 'editor-protection');

    try {
      const humanAlias = path.join(systemEnvironment, 'alias');

      await fs.symlink(
        path.join(systemEnvironment, '.ssh'),
        humanAlias,
        process.platform === 'win32' ? 'junction' : 'dir',
      );

      const humanPath = path.join(humanAlias, 'document.txt');
      const humanDocument = document(humanPath, 'synthetic protected document');

      host.editor = { document: humanDocument };
      host.documents = [humanDocument];

      expect(await request(port, '/active-file')).toMatchObject({
        status: 403,
        body: { path: humanPath, protected: true },
      });

      expect((await request(port, '/open-files')).body).toEqual({
        files: [{ path: humanPath, protected: true }],
      });
    } finally {
      await fs.rm(systemEnvironment, { recursive: true, force: true });
    }
  });

  it('stops listening when disposed, and can be disposed twice', async () => {
    runtime.dispose();
    runtime.dispose();

    await expect(request(port, '/open-files')).rejects.toThrow();
  });

  it('tries the next port when the first is taken, so several windows can each have a bridge', async () => {
    const second = createBridgeServer();
    const secondPort = await listening(second);

    expect(secondPort).not.toBe(port);

    second.dispose();
  });

  it('gives up with an error, without crashing, when no port is free', async () => {
    const blockers: net.Server[] = [];

    try {
      for (let offset = 0; offset < 20; offset++) {
        const blocker = net.createServer();

        await new Promise<void>((resolve) => {
          blocker.once('error', () => resolve());
          blocker.listen(VSCODE_PORT + offset, '127.0.0.1', () => resolve());
        });
        blockers.push(blocker);
      }

      const none = createBridgeServer();

      await new Promise((resolve) => setTimeout(resolve, 200));

      expect(none.port).toBeUndefined();
      expect(console.error).toHaveBeenCalled();
      none.dispose();
    } finally {
      for (const blocker of blockers) {
        blocker.close();
      }
    }
  });
});
