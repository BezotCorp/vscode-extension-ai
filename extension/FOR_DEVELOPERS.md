# PyehaAI — For Developers

This document is the entry point for developers working on the PyehaAI codebase.

[Documentation in English and French →](docs/docs_index.md)

## Getting Started

Development requires:

- Visual Studio Code
- Node.js
- pnpm
- Rust with Clippy and rustfmt

From the workspace root, install the dependencies with:

    pnpm install

Generate internationalization resources and compile the extension
from the workspace root with:

    ./scripts/common/generate-internationalization.sh
    ./scripts/common/compile-extension.sh

Run the shared local and CI validation with:

    ./scripts/tests/test-integration.sh

Open the repository in Visual Studio Code and launch the included Extension Development Host configuration to run the development version of the extension.

## Repository Overview

PyehaAI is a TypeScript VS Code extension.

The main runtime code is located under `src/`, relative to the extension directory.

Important areas include:

- `src/chat/` — conversations and sessions
- `src/i18n/` — localization
- `src/permissions/` — permissions and resource access
- `src/tools/` — built-in AI tools
- `src/webview/` — extension user interface

## Architecture

To understand the current technical architecture:

[Read the architecture documentation →](docs/en/architecture.md)

## Current Development Work

To see remaining implementation and validation work:

[View open issues →](https://github.com/BezotCorp/vscode-extension-ai/issues)

## Tests

### Unit Tests

Unit tests are kept close to the code they cover, inside a `tests/` subdirectory of the corresponding module.

Example:

```text
src/
  permissions/
    protected_resources.ts
    tests/
      protected_resources.test.ts
```

Use `*.test.ts` for unit test files. Run only these tests with:

    pnpm --dir extension exec vitest run src/

### Integration Tests

Integration tests that exercise interactions between multiple modules are stored under the extension-level `tests/integration/` directory.

Example:

```text
tests/
  integration/
    permissions_and_tools.test.ts
```

The shared validation script builds the Rust environment preparer and sets `TEST_ENVIRONMENT_PREPARER` for integration tests that need prepared projects. Cargo validation tests default to the normal temporary directory because they run compiled binaries; if `TEST_RAM_ROOT` is set, it must permit execution. Run the shared validation from the repository root:

    ./scripts/tests/test-integration.sh

### End-to-End Tests

End-to-end tests that exercise complete application workflows are stored under `tests/e2e/`.

Example:

```text
tests/
  e2e/
    conversation_tool_flow.test.ts
```

### Performance Tests

Performance tests are stored under `tests/performance/`.

Example:

```text
tests/
  performance/
    search_text.performance.test.ts
```

Performance tests are kept separate from normal unit and integration test runs unless explicitly included.

## Contributing

To contribute changes to PyehaAI:

[Read the contribution guidelines →](../CONTRIBUTING.md)

## Product Documentation

For installation, configuration and usage of the extension:

[Read the README →](README.md)
