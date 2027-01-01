# Contributing to BezotCorp AI

Contributions to BezotCorp AI are welcome.

## Contributions

Keep each contribution focused on a clear change.

Avoid unrelated modifications in the same contribution.

## Conformity

The repository uses the standalone Standardizer.

Install it with:

    ./scripts/local/install-standardizer.sh

The pre-commit hook runs:

    standardizer fix
    pnpm run check:typescript-libraries

Check conformity without modifying files:

    standardizer check

Standardizer manages file selection and protects local changes.
Its implementation and behavior are maintained independently
of this workspace.

## Commit Messages

Only these commit prefixes are accepted:

- `feat:` for new functionality
- `fix:` for bug fixes
- `chore:` for maintenance, cleanup and refactoring

No other commit prefix is used.

## Tests

The pre-push hook, CI and release preparation use the same validation
entrypoint:

    ./scripts/tests/test-integration.sh

It runs workspace-wide Clippy and Rust tests with locked dependencies,
generates internationalization resources, checks the TypeScript libraries,
compiles the extension and runs the TypeScript tests.

CI additionally runs `standardizer check` and verifies that validation
does not leave modifications to tracked files.

Component-specific testing conventions are maintained with each component.

See the [extension developer guide](extension/FOR_DEVELOPERS.md).

## Issue Management

Issue management follows the
[common BezotCorp conventions](https://github.com/BezotCorp/.github/blob/main/docs/issue-management.md).

Repository-specific functional classification is documented in:

- [Domains and subdomains](docs/domains/README.md)

## Pull Requests

Describe clearly what the change does and why it is needed.

Keep the pull request limited to the change being proposed.

---

[← Back to the developer guide](extension/FOR_DEVELOPERS.md)
