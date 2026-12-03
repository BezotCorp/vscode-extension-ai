import type { RepositoryContext } from './repository_context';

export function summarizeRepositoryContext(repository: RepositoryContext): string | undefined {
  const lines: string[] = [];

  if (
    repository.capabilities?.some(
      (capability) => capability.kind === 'format' && capability.management === 'repository',
    )
  ) {
    lines.push('- Formatting is repository-managed.');
  }

  if (hasActiveAutomation(repository, 'validate')) {
    lines.push('- Validation is automated by active repository hooks.');
  }

  if (hasActiveAutomation(repository, 'test')) {
    lines.push('- Tests are automated by active repository hooks.');
  }

  if (repository.hooks?.declared) {
    if (repository.hooks.active) {
      lines.push('- Repository hooks are active.');
    } else {
      lines.push('- Repository hooks are defined but inactive. Do not assume their automation will run.');

      if (repository.hooks.installationAvailable) {
        lines.push('- A repository-provided hook installation mechanism exists.');
      }
    }
  }

  return lines.length > 0 ? ['Repository guidance:', ...lines].join('\\n') : undefined;
}

function hasActiveAutomation(repository: RepositoryContext, kind: 'validate' | 'test'): boolean {
  return (
    repository.capabilities?.some((capability) => capability.kind === kind && capability.automation?.active === true) ??
    false
  );
}
