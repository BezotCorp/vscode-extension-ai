import * as vscode from 'vscode';
import type { ProcessIsolationMode } from './process_isolation_mode';

export function getProcessIsolationMode(): ProcessIsolationMode {
  const setting = vscode.workspace.getConfiguration('bezotcorpAi').inspect<string>('processIsolation');

  const value = setting?.globalValue ?? 'disabled';

  switch (value) {
    case 'disabled':
    case 'workspace':
    case 'workspaceOffline':
      return value;
    default:
      throw new Error('Invalid process isolation configuration.');
  }
}
