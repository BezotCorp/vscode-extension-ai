import { randomUUID } from 'node:crypto';
import { BoundedText } from './bounded_text';
import type { ManagedProcess } from './managed_process';
import type { ProcessRunOptions } from './process_run_options';
import type { ProcessRunResult } from './process_run_result';
import { runProcess } from './run_process';

const MAX_PROCESSES = 32;
const MAX_RUNNING_PROCESSES = 8;

export class ProcessManager {
  private readonly processes = new Map<string, ManagedProcess>();
  private disposed = false;

  list(): ManagedProcess[] {
    return [...this.processes.values()];
  }

  get(id: string): ManagedProcess | undefined {
    return this.processes.get(id);
  }

  async start(options: ProcessRunOptions): Promise<ManagedProcess> {
    if (this.disposed || options.signal?.aborted) {
      throw new Error('Process manager is unavailable or execution was cancelled.');
    }

    const active = this.list().filter((entry) => entry.state !== 'finished');

    if (active.length >= MAX_RUNNING_PROCESSES) {
      throw new Error('Too many active processes. Stop an existing process first.');
    }

    while (this.processes.size >= MAX_PROCESSES) {
      const oldest = this.list().find((entry) => entry.state === 'finished');

      if (!oldest) {
        throw new Error('Process capacity reached.');
      }

      this.processes.delete(oldest.id);
    }

    const entry: ManagedProcess = {
      id: randomUUID(),
      executable: options.executable,
      args: [...options.args],
      cwd: options.cwd,
      startedAt: Date.now(),
      state: 'starting',
      controller: new AbortController(),
      stdout: new BoundedText(),
      stderr: new BoundedText(),
    };

    this.processes.set(entry.id, entry);

    let notifyStarted: () => void = () => undefined;
    const started = new Promise<void>((resolve) => {
      notifyStarted = resolve;
    });

    const cancelStartup = () => entry.controller.abort();
    options.signal?.addEventListener('abort', cancelStartup, { once: true });

    entry.completion = runProcess({
      ...options,
      signal: entry.controller.signal,
      onStarted: () => {
        if (entry.state === 'starting') {
          entry.state = 'running';
        }

        notifyStarted();
      },
      onOutput: (stream, chunk) => {
        entry[stream].append(chunk);
      },
    })
      .catch(
        (error: unknown): ProcessRunResult => ({
          started: false,
          spawnError: { message: String(error) },
          exitCode: null,
          terminatedBySignal: null,
          timedOut: false,
          aborted: entry.controller.signal.aborted,
          stdout: entry.stdout.toString(),
          stderr: entry.stderr.toString(),
          truncated: entry.stdout.truncated || entry.stderr.truncated,
          durationMs: Date.now() - entry.startedAt,
        }),
      )
      .then((result) => {
        entry.result = result;
        entry.state = 'finished';
        notifyStarted();

        return result;
      });

    try {
      await started;
      return entry;
    } finally {
      options.signal?.removeEventListener('abort', cancelStartup);
    }
  }

  async stop(id: string): Promise<ManagedProcess | undefined> {
    const entry = this.get(id);

    if (!entry) {
      return undefined;
    }

    if (entry.state !== 'finished') {
      entry.state = 'stopping';
      entry.controller.abort();
      await entry.completion;
    }

    return entry;
  }

  async dispose(): Promise<void> {
    this.disposed = true;

    await Promise.all(this.list().map((entry) => this.stop(entry.id)));
    this.processes.clear();
  }
}

export const processManager = new ProcessManager();
