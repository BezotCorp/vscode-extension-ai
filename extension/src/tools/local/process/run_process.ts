import { spawn } from 'node:child_process';
import { KILL_GRACE_MS } from '../../../process_limits';
import { BoundedText } from './bounded_text';
import { isolatedProcessOptions } from './isolated_process_options';
import type { ProcessRunOptions } from './process_run_options';
import type { ProcessRunResult } from './process_run_result';

export function runProcess(options: ProcessRunOptions): Promise<ProcessRunResult> {
  return new Promise((resolve) => {
    const startedAt = Date.now();
    const stdout = new BoundedText();
    const stderr = new BoundedText();
    const finish = (partial: Partial<ProcessRunResult>) =>
      resolve({
        started: true,
        exitCode: null,
        terminatedBySignal: null,
        timedOut: false,
        aborted: false,
        stdout: stdout.toString(),
        stderr: stderr.toString(),
        truncated: stdout.truncated || stderr.truncated,
        durationMs: Date.now() - startedAt,
        ...partial,
      });

    if (options.signal?.aborted) {
      finish({ started: false, aborted: true });
      return;
    }

    let launch: ProcessRunOptions;

    try {
      launch = isolatedProcessOptions(options);
    } catch (error) {
      finish({
        started: false,
        spawnError: {
          code: 'ISOLATION_UNAVAILABLE',
          message: error instanceof Error ? error.message : String(error),
        },
      });
      return;
    }

    const child = spawn(launch.executable, launch.args, {
      cwd: launch.cwd,
      shell: false,
      env: launch.env,
      // Own process group on POSIX so cancellation also stops child processes.
      detached: process.platform !== 'win32',
      stdio: ['ignore', 'pipe', 'pipe'],
    });

    let spawned = false;
    let timedOut = false;
    let aborted = false;
    let killTimer: NodeJS.Timeout | undefined;

    const terminate = (killSignal: NodeJS.Signals) => {
      try {
        if (process.platform !== 'win32' && child.pid) {
          process.kill(-child.pid, killSignal);
        } else {
          child.kill(killSignal);
        }
      } catch {
        // The process is already gone.
      }
    };
    const stop = () => {
      if (killTimer !== undefined) {
        return;
      }

      terminate('SIGTERM');
      killTimer = setTimeout(() => terminate('SIGKILL'), KILL_GRACE_MS);
    };
    const timeoutTimer = setTimeout(() => {
      timedOut = true;
      stop();
    }, options.timeoutMs);
    const onAbort = () => {
      aborted = true;
      stop();
    };
    const cleanup = () => {
      clearTimeout(timeoutTimer);
      clearTimeout(killTimer);
      options.signal?.removeEventListener('abort', onAbort);
    };

    options.signal?.addEventListener('abort', onAbort, { once: true });
    child.stdout.setEncoding('utf8');
    child.stderr.setEncoding('utf8');
    child.stdout.on('data', (chunk: string) => {
      stdout.append(chunk);
      options.onOutput?.('stdout', chunk);
    });
    child.stderr.on('data', (chunk: string) => {
      stderr.append(chunk);
      options.onOutput?.('stderr', chunk);
    });
    child.on('spawn', () => {
      spawned = true;
      options.onStarted?.();
    });

    child.on('error', (error: NodeJS.ErrnoException) => {
      if (spawned) {
        return;
      }

      cleanup();
      finish({
        started: false,
        spawnError: { code: error.code, message: error.message },
      });
    });

    child.on('close', (exitCode, terminatedBySignal) => {
      cleanup();
      finish({ exitCode, terminatedBySignal, timedOut, aborted });
    });
  });
}
