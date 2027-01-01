# Domains and subdomains

[← Back to workspace documentation](../../README.md) · [Language selection](../README.md)

This document defines the functional classification of issues
for BezotCorp AI.

The common rules are defined in the
[BezotCorp issue management conventions](https://github.com/BezotCorp/.github/blob/main/docs/issue-management.md).

Domains and subdomains describe functional responsibilities,
independently of issue status, nature, hierarchy and implementation
structure.

## Artificial intelligence

Label: `domain: artificial intelligence`

Covers artificial intelligence capabilities and their integration
into the application.

| Subdomain                       | Responsibility                                                      |
| ------------------------------- | ------------------------------------------------------------------- |
| `subdomain: model integration`  | AI providers, model integration and model capabilities.             |
| `subdomain: context and memory` | Context management, persistent memory, consolidation and retrieval. |

## Application services

Label: `domain: application services`

Covers the services supporting application operation.

| Subdomain                    | Responsibility                                                      |
| ---------------------------- | ------------------------------------------------------------------- |
| `subdomain: data management` | Persistence, storage and data lifecycle management.                 |
| `subdomain: security`        | Permissions, authorization, authentication and resource protection. |
| `subdomain: communication`   | Communication protocols, transports and service connectivity.       |

## Development environments

Label: `domain: development environments`

Covers application compatibility with development environments.

| Subdomain                          | Responsibility                                              |
| ---------------------------------- | ----------------------------------------------------------- |
| `subdomain: workspace integration` | Local, remote and virtual workspaces and their integration. |

## Software engineering

Label: `domain: software engineering`

Covers software development, generation, validation and delivery.

| Subdomain                       | Responsibility                                                    |
| ------------------------------- | ----------------------------------------------------------------- |
| `subdomain: code generation`    | Language transpilation and source code generation.                |
| `subdomain: release management` | Version analysis, release preparation, packaging and publication. |

## Classification

An issue may concern multiple domains and subdomains.

Each assigned subdomain must be accompanied by its corresponding
domain label.

For example, work concerning communication security may use:

```text
domain: application services
subdomain: communication
subdomain: security
```

The taxonomy describes responsibilities rather than individual
libraries, packages, executables or directories.

---

[Contributing](../../../CONTRIBUTING.md)
