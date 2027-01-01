import * as fs from 'node:fs';
import * as path from 'node:path';
import * as vscode from 'vscode';

import { parseResourceUri, resourcePath } from '../workspace';
import { pathMatches } from './path_matches';
import { DEFAULT_PROTECTED, TEMPLATE_SUFFIX } from './protected_resource_patterns';

function addedProtectedPatterns(): string[] {
  const added = vscode.workspace.getConfiguration('bezotcorpAi').inspect<string[]>('protectedPaths')?.globalValue;

  return Array.isArray(added) ? added.filter((item) => typeof item === 'string') : [];
}

export function getProtectedPatterns(): string[] {
  return [...DEFAULT_PROTECTED, ...addedProtectedPatterns()];
}

// The pattern that protects this resource, if any.
//
// Explicit user rules always win. Template filenames are exempt only from
// built-in rules that match the filename itself; a protected ancestor such as
// .ssh still protects everything below it.
export function isProtectedResource(resource: string): string | undefined {
  const roots = (vscode.workspace.workspaceFolders ?? []).map((folder) => resourcePath(folder.uri));

  return protectedPattern(resource, roots);
}

// An editor may have been opened through an alias. Keep its displayed path,
// but withhold its buffer if either the displayed or filesystem path is protected.
export function isProtectedLocalDocument(resource: string): string | undefined {
  const lexical = isProtectedResource(resource);

  if (lexical !== undefined) {
    return lexical;
  }

  const roots = (vscode.workspace.workspaceFolders ?? [])
    .filter((folder) => folder.uri.scheme === 'file')
    .map((folder) => canonicalOrOriginal(folder.uri.fsPath));

  return protectedPattern(canonicalOrOriginal(resource), roots);
}

function canonicalOrOriginal(resource: string): string {
  try {
    return fs.realpathSync.native(resource);
  } catch {
    // An unsaved or removed document may no longer have a filesystem entry.
    return resource;
  }
}

function protectedPattern(resource: string, roots: string[]): string | undefined {
  const added = addedProtectedPatterns();

  const explicit = added.find((pattern) => pathMatches(pattern, resource, roots));

  if (explicit !== undefined) {
    return explicit;
  }

  const builtIn = DEFAULT_PROTECTED.filter((pattern) => pathMatches(pattern, resource, roots));

  if (builtIn.length === 0) {
    return undefined;
  }

  const basename = resourceBasename(resource);

  if (TEMPLATE_SUFFIX.test(basename)) {
    const ancestorProtection = builtIn.find((pattern) => !pathMatches(pattern, basename, []));

    if (ancestorProtection === undefined) {
      return undefined;
    }

    return ancestorProtection;
  }

  return builtIn[0];
}

function resourceBasename(resource: string): string {
  const uri = parseResourceUri(resource);

  return uri ? path.posix.basename(uri.path) : path.basename(resource);
}
