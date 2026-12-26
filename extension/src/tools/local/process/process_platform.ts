import type { ChildProcess } from 'node:child_process';

// What starting and stopping a program does differently from one system to another.
export type ProcessPlatform = {
  detached: boolean;
  terminate(child: ChildProcess, signal: NodeJS.Signals): void;
};
