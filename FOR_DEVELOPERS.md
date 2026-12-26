# BezotCorp AI — For Developers

This document is the entry point for developers working on the BezotCorp AI codebase.

[Documentation in English and French →](docs/docs_index.md)

## Getting Started

Development requires:

- Visual Studio Code
- Node.js
- pnpm
- Rust with Clippy and rustfmt

Install the dependencies with:

    pnpm install

Generate internationalization resources and compile the extension with:

    ./scripts/common/generate-internationalization.sh
    ./scripts/common/compile-extension.sh

Run the shared local and CI validation with:

    ./scripts/tests/test-integration.sh

Open the repository in Visual Studio Code and launch the included Extension Development Host configuration to run the development version of the extension.

## Repository Overview

BezotCorp AI is a TypeScript VS Code extension.

The main runtime code is located under `src/`.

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

[View the current TODO →](docs/en/todo.md)

## Contributing

To contribute changes to BezotCorp AI:

[Read the contribution guidelines →](CONTRIBUTING.md)

## Product Documentation

For installation, configuration and usage of the extension:

[Read the README →](README.md)
