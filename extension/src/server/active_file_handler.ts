import type * as http from 'node:http';
import * as vscode from 'vscode';

import { sharedDocument } from './shared_document';

export function handleActiveFile(res: http.ServerResponse): void {
  const editor = vscode.window.activeTextEditor;
  const shared = editor && sharedDocument(editor.document);

  if (!shared) {
    res.writeHead(404);
    res.end(JSON.stringify({ error: 'no active file' }));
    return;
  }

  if ('protected' in shared) {
    res.writeHead(403);
    res.end(JSON.stringify({ error: 'this file is a protected resource', path: shared.path, protected: true }));
    return;
  }

  res.writeHead(200);
  res.end(JSON.stringify(shared));
}
