import type * as vscode from 'vscode';

import { isProtectedLocalDocument } from '../permissions/protected_resources';

// The one rule both routes follow: only saved local files are shared, and a protected one never with its content.
export function sharedDocument(
  document: vscode.TextDocument,
): { path: string; content: string } | { path: string; protected: true } | undefined {
  if (document.isUntitled || document.uri.scheme !== 'file') {
    return undefined;
  }

  const path = document.uri.fsPath;

  return isProtectedLocalDocument(path) ? { path, protected: true } : { path, content: document.getText() };
}
