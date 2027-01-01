import { configDefaults, defineConfig } from 'vitest/config';

// These Git integration suites still exercise POSIX-specific process and installer behavior.
const posixOnly = [
  'tests/integration/tools/local/git/git_tools.test.ts',
  'tests/integration/tools/local/git/install_repository_hooks_tool.test.ts',
  'tests/integration/tools/local/git/run_git.test.ts',
];

export default defineConfig({
  test: {
    exclude: [...configDefaults.exclude, 'tests/performance/**', ...(process.platform === 'win32' ? posixOnly : [])],
  },
});
