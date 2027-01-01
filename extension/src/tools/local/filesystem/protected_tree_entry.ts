import * as vscode from 'vscode';

import { resourcePath } from '../../../workspace';

export type ProtectedTreeEntry = {
  source: vscode.Uri;
  destination?: vscode.Uri;
  isDirectory: boolean;
};

// Finds the first descendant whose source path or corresponding destination
// path is protected. Symbolic-link directories are not traversed because a
// recursive filesystem operation affects the link itself, not its target tree.
export async function findProtectedTreeEntry(
  sourceRoot: vscode.Uri,
  isProtected: (path: string) => boolean,
  signal?: AbortSignal,
  destinationRoot?: vscode.Uri,
): Promise<ProtectedTreeEntry | undefined> {
  for await (const entry of protectedTreeEntries(sourceRoot, isProtected, signal, destinationRoot)) {
    return entry;
  }

  return undefined;
}

// Consumers can stop at the first result or inspect the complete protected scope.
export async function* protectedTreeEntries(
  sourceRoot: vscode.Uri,
  isProtected: (path: string) => boolean,
  signal?: AbortSignal,
  destinationRoot?: vscode.Uri,
): AsyncGenerator<ProtectedTreeEntry> {
  for (const [name, type] of await vscode.workspace.fs.readDirectory(sourceRoot)) {
    if (signal?.aborted) {
      throw new Error('Generation aborted');
    }

    const source = vscode.Uri.joinPath(sourceRoot, name);
    const destination = destinationRoot ? vscode.Uri.joinPath(destinationRoot, name) : undefined;
    const isDirectory = Boolean(type & vscode.FileType.Directory);

    if (isProtected(resourcePath(source)) || (destination !== undefined && isProtected(resourcePath(destination)))) {
      yield { source, destination, isDirectory };

      // Confirmation covers this protected subtree as a whole.
      if (isDirectory) {
        continue;
      }
    }

    if (isDirectory && !(type & vscode.FileType.SymbolicLink)) {
      yield* protectedTreeEntries(source, isProtected, signal, destination);
    }
  }
}
