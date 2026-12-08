import type { ProcessPlatform } from './process_platform';

export const windowsPlatform: ProcessPlatform = {
  detached: false,
  terminate(child, signal) {
    child.kill(signal);
  },
};
