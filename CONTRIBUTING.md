# Contributing to BezotCorp AI

Contributions to BezotCorp AI are welcome.

## Contributions

Keep each contribution focused on a clear change.

Avoid unrelated modifications in the same contribution.

## Conformity

The repository uses the standalone Standardizer.

Install it with:

    cargo install standardizer --locked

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

Component-specific testing conventions are maintained with each component.

See the [extension developer guide](extension/FOR_DEVELOPERS.md).

## Pull Requests

Describe clearly what the change does and why it is needed.

Keep the pull request limited to the change being proposed.

---

[← Back to the developer guide](extension/FOR_DEVELOPERS.md)
