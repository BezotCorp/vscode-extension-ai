import * as path from 'node:path';

import { t } from '../../../i18n';
import type { ToolExecutionResult } from '../..';
import { readRepositoryPaths } from './git_arguments';
import { FOLDER_PARAMETER } from './git_folder_parameter';
import type { GitPlan } from './git_plan';
import { GitTool } from './git_tool';

export class GitAddTool extends GitTool {
  readonly id = 'git_add';
  readonly name = 'Git Add';
  readonly readOnlyCompatible = false;
  readonly permissionDefault = 'ask' as const;
  readonly description =
    'Stages files or folders for the next commit (git add). Paths are required; a directory stages the selected changes below it. There is no implicit add everything.';
  readonly parameters = {
    type: 'object' as const,
    properties: {
      paths: {
        type: 'array',
        items: { type: 'string' },
        description: 'Files or folders to stage (1 to 50).',
      },
      folder: FOLDER_PARAMETER,
    },
    required: ['paths'],
  };

  protected async plan(
    input: unknown,
    repository: string,
    signal?: AbortSignal,
  ): Promise<GitPlan | ToolExecutionResult> {
    const paths = await readRepositoryPaths(input, 'paths', repository, true);

    if (paths instanceof Error) {
      return this.reject(paths.message);
    }

    const reaches = await this.selection(paths.pathspecs, repository, signal);

    if (reaches instanceof Error) {
      return this.reject(reaches.message);
    }

    return {
      reaches,
      args: ['add', '--', ...paths.pathspecs],
      action: `stage ${paths.absolute.length} path(s) with git`,
      actionLabel: t('action.git.add', { count: paths.absolute.length }),
      detail: paths.absolute.join('\n'),
      paths: paths.absolute,
    };
  }

  // The files git itself would stage below these paths, so that its own ignore rules decide what is selected.
  private async selection(pathspecs: string[], repository: string, signal?: AbortSignal): Promise<string[] | Error> {
    const run = await this.prepare(
      ['ls-files', '-z', '--others', '--modified', '--exclude-standard', '--', ...pathspecs],
      repository,
      signal,
    );

    // Outside a repository there is nothing to stage, and `git add` itself reports it.
    if (run.started && run.exitCode !== 0 && /not a git repository/i.test(run.stderr)) {
      return [];
    }

    if (!run.started || run.exitCode !== 0 || run.truncated) {
      return new Error('Git could not list what would be staged, so nothing was staged. Name fewer paths.');
    }

    return [...new Set(run.stdout.split('\0').filter(Boolean))]
      .map((relative) => path.join(repository, relative))
      .sort();
  }
}
