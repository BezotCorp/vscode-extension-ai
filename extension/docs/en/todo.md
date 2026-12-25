# BezotCorp AI — TODO

[Documentation](../docs_index.md) · [Français](../fr/todo.md)

This document tracks only work that remains open.

## Unsupported Workspace Types

- Enable the extension and its tools to operate in remote development environments.
- Enable the extension to operate in workspaces without direct access to files on disk.

## Custom Backend

- Add tool support to the custom backend provider.

## Persistence Architecture

- Separate domain logic from persistence mechanisms.
- Migrate existing conversation and permission persistence to the new architecture.

## Persistent Memory

Reference: [memory_ai_system.md](memory_ai_system.md).

- Implement the persistent memory subsystem in Rust.
- Implement the storage engine executable.
- Implement the symbolic consolidation engine executable.
- Implement the symbolic context-preparation engine executable.
- Implement durable storage with identities, temporal order and provenance.
- Implement conversation branches and revisions.
- Implement Restricted, Extended, Advanced and Universal memory levels.
- Implement incremental symbolic consolidation while preserving retained originals.
- Implement symbolic context preparation, retrieval and reinjection.
- Integrate memory capture with conversations, tools, MCP and permissions.
- Implement disk-budget and retention mechanisms.
- Implement memory consultation and configuration inside VS Code.

---

[← Back to the developer guide](../../FOR_DEVELOPERS.md)
