# Language Transpiler

Language Transpiler projects supported Rust declarations and behavior
into TypeScript packages.

## Configuration

A configuration groups source projects by target language and supported
JavaScript runtimes.

```json
{
  "groups": [
    {
      "target": "typescript",
      "runtimes": ["node", "browser", "generic"],
      "projects": [
        {
          "source": "rust/domain",
          "output": "generated/domain"
        },
        {
          "source": "rust/application",
          "output": "generated/application"
        }
      ]
    }
  ]
}
```

Paths are relative to the configuration file.

Use `runtime` for a single runtime or `runtimes` for several runtimes.
These properties are mutually exclusive.

Supported runtime identifiers are:

- `node`
- `bun`
- `deno`
- `browser`
- `generic`

A runtime identifier selects a generation environment. It does not imply
that every Rust standard-library feature is available in that environment.

The legacy `crates` configuration remains accepted.

## Commands

```bash
language-transpiler generate --config language-transpiler.json
language-transpiler check --config language-transpiler.json
```

`generate` analyses the configured Cargo projects, resolves their dependency
graph, generates TypeScript and validates the packages in temporary
directories before writing generated output.

`check` performs the same generation and validation without updating
the generated packages.

Neither command installs JavaScript dependencies.

The required TypeScript compiler and runtime-specific validation tools
must already be available.

## Generated packages

A single-runtime package contains:

- `src/`
- `dist/`
- `package.json`
- `tsconfig.json`
- `.language-transpiler-files`

A multi-runtime library contains separate source and distribution
directories for each runtime, runtime-specific TypeScript configurations
and a root project-reference configuration.

Its package manifest exposes conditional exports for the configured
runtimes. When a generic variant exists, it also provides a default
export condition.

Generated JavaScript uses ECMAScript modules.

## Dependencies

Local Cargo dependencies must be included in the transpiler configuration.

A dependent package can only request a runtime explicitly supported by
its dependency.

During validation, TypeScript paths and project references resolve local
generated packages without installing them.

The published package manifest contains dependency names and Cargo package
versions, not temporary filesystem paths.

A publishable package cannot depend on a private generated package.

## Publication

Cargo package names, versions and publication policies determine the
generated package metadata.

Successful generation writes a JSON publication plan to standard output.
Progress and diagnostic messages are written to standard error.

Publication batches follow the local Cargo dependency graph:

```json
{
  "publication": {
    "typescript": [
      [
        {
          "name": "domain",
          "version": "0.1.0",
          "path": "/absolute/path/generated/domain"
        }
      ],
      [
        {
          "name": "application",
          "version": "0.1.0",
          "path": "/absolute/path/generated/application"
        }
      ]
    ]
  }
}
```

Packages in the same batch can be published independently.
Later batches may depend on earlier batches.

The transpiler does not publish packages itself.

## File ownership

Generated files are tracked by `.language-transpiler-files`.

Generation refuses to overwrite conflicting unmanaged files and removes
obsolete generated projections without deleting unrelated files.

Validation failures are detected before package output is updated.
Filesystem failures during the subsequent write phase are not covered
by a cross-package filesystem transaction.

## Current limitations

This is a source transpiler for a supported subset of Rust, not a complete
implementation of the Rust compiler or its runtime.

Unsupported constructs and incompatible runtime capabilities must be
rejected rather than silently approximated.

Executable generation is currently limited to a single Node binary.
Multi-runtime distributions currently support libraries.

Deno validation requires an existing Deno executable. The TypeScript
compiler must also be able to compile the generated types.
