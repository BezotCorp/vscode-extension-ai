import { baseEnvironment } from '../../base_environment';
import { runProcess } from '../process/run_process_common';
import type { GitRunOptions } from './git_run_options';
import type { GitRunResult } from './git_run_result';
import { SAFETY_OPTIONS } from './git_safety_options';

// Git tools can only execute git with their validated arguments.
export function runGit(options: GitRunOptions): Promise<GitRunResult> {
  return runProcess({
    ...options,
    executable: 'git',
    args: [...SAFETY_OPTIONS, ...options.args],
    env: {
      ...baseEnvironment([
        'SSH_AUTH_SOCK',
        'XDG_CONFIG_HOME',
        'GIT_AUTHOR_NAME',
        'GIT_AUTHOR_EMAIL',
        'GIT_COMMITTER_NAME',
        'GIT_COMMITTER_EMAIL',
      ]),
      // No prompt can be answered: a missing credential or an editor request must fail, not hang.
      GIT_TERMINAL_PROMPT: '0',
      GIT_EDITOR: 'true',
      GIT_PAGER: 'cat',
      LC_MESSAGES: 'C',
      GIT_SSH_COMMAND: process.env.GIT_SSH_COMMAND ?? 'ssh -o BatchMode=yes',
    },
  });
}
