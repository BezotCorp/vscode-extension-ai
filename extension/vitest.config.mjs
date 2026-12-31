import { configDefaults, defineConfig } from 'vitest/config';

// These suites start real programs (git, an MCP server) or run the file tools against a real folder through a fake
// `vscode` that uses POSIX paths, `sh` and symbolic links. They are verified on Linux only; on Windows they are left
// out until the fake is made to follow Windows paths, so that the rest of the suite still runs there.
const posixOnly = [
  'src/mcp/tests/**',
  'src/tools/local/git/tests/**',
  'tests/integration/mcp/mcp_client.test.ts',
  'tests/integration/mcp/mcp_manager.test.ts',
  'tests/integration/mcp/mcp_tool.test.ts',
  'tests/integration/tools/default_tools.test.ts',
  'tests/integration/tools/list_tool_permissions.test.ts',
  'tests/integration/tools/local/filesystem/file_tools_changes.test.ts',
  'tests/integration/tools/local/filesystem/file_tools_flow.test.ts',
  'tests/integration/tools/local/filesystem/file_tools_listing.test.ts',
  'tests/integration/tools/local/filesystem/write_file_pipeline.test.ts',
  'tests/integration/tools/local/git/git_repository_paths.test.ts',
  'tests/integration/tools/local/git/git_tools.test.ts',
  'tests/integration/tools/local/git/install_repository_hooks_tool.test.ts',
  'tests/integration/tools/local/git/run_git.test.ts',
  'tests/integration/workspace/detect_structural_workspace.test.ts',
  'tests/integration/workspace/open_document.test.ts',
  'tests/integration/workspace/resolve_path.test.ts',
];

export default defineConfig({
  test: {
    exclude: [...configDefaults.exclude, 'tests/performance/**', ...(process.platform === 'win32' ? posixOnly : [])],
  },
});
