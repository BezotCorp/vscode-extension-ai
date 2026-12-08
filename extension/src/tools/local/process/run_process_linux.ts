import type { ProcessPlatform } from './process_platform';

// Also used on macOS.
export const linuxPlatform: ProcessPlatform = {
  // Own process group so cancellation also stops child processes.
  detached: true,
  terminate(child, signal) {
    if (child.pid) {
      process.kill(-child.pid, signal);
    } else {
      child.kill(signal);
    }
  },
};
