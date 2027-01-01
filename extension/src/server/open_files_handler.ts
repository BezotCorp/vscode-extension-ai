import type * as http from 'node:http';
import * as vscode from 'vscode';

import { sharedDocument } from './shared_document';

export function handleOpenFiles(res: http.ServerResponse): void {
  const files = vscode.workspace.textDocuments.map(sharedDocument).filter((shared) => shared !== undefined);

  res.writeHead(200);
  res.end(JSON.stringify({ files }));
}
