# BezotCorp AI

![BezotCorp AI](assets/banner.png)

**A local-first AI coding assistant for VS Code.**

BezotCorp AI brings AI directly into VS Code while keeping you in control of the models, tools and infrastructure you use.

Use a local Ollama model, connect your own backend, and let the assistant read your project, modify files, work with Git, access configured MCP tools and keep multiple conversations inside VS Code.

---

## Why BezotCorp AI?

BezotCorp AI is designed for developers who want an AI assistant without giving up control of their environment.

- Use local models with Ollama
- Connect your own AI backend
- Keep conversations directly inside VS Code
- Let the AI inspect and modify project files
- Use dedicated Git tools
- Connect MCP servers
- Control what the AI is allowed to do
- Use the interface in English or French
- No mandatory cloud service

---

## AI Chat

Chat with your AI without leaving VS Code.

- Streaming responses
- Multiple conversations
- Persistent conversation history
- Rename conversations
- Archive and restore conversations
- Trash and permanently delete conversations
- Clear the current conversation
- Stop generation at any time
- Tool calls and results kept with the conversation

---

## Project Context

The assistant can inspect your project when it needs more context.

It can:

- Read files
- Read several files at once
- List folders and project structure
- Search text across files
- Use the active editor file as context

The AI does not automatically receive your entire project.

---

## File Operations

BezotCorp AI can make changes directly in your project.

It can:

- Create files
- Update existing files
- Modify several files in one tool call
- Move and rename files or folders
- Delete files or folders

For file updates, the extension checks that the file still matches the context the AI worked from before applying the change.

Existing-file updates also use safety copies and integrity verification so interrupted or invalid writes can be detected and recovered.

---

## Git Operations

The assistant can work with Git through dedicated operations.

Supported operations include:

- Status
- Diff
- Log
- Show commits
- List branches
- Stage and unstage files
- Create commits
- Create and switch branches
- Fetch
- Pull
- Push

The dedicated Git tools expose specific Git operations. General program execution is also available through the separately authorized process tools.

---

## Program and Process Execution

The assistant can execute development tools, compilers, tests, package
managers, scripts and other programs independently of the programming
language used by the project.

| Tool                  | Purpose                                                     |
| --------------------- | ----------------------------------------------------------- |
| `execute_command`     | Execute a program and return its output and exit status.    |
| `start_process`       | Start a background program and return a managed process ID. |
| `list_processes`      | List managed processes.                                     |
| `get_process_status`  | Inspect a managed process.                                  |
| `read_process_output` | Read collected standard output and standard error.          |
| `stop_process`        | Stop a managed process.                                     |

Programs receive an executable and an explicit argument array rather than
an implicitly interpreted shell command. A shell or script interpreter can
also be launched explicitly.

Execution starts in a filesystem-backed workspace folder or one of its
subdirectories. The extension requires a trusted workspace.

Starting and stopping programs use the existing permission system and ask
by default. Explicit permission decisions and autonomy modes still apply.
Read-only mode does not permit starting or stopping programs.

Background processes remain available across AI generations. The extension
keeps up to eight active background processes and retains up to 32 process
records. Completed records are evicted when capacity is reached.

Output is bounded in memory. Foreground execution defaults to a two-minute
timeout and supports up to ten minutes. Background execution supports up to
24 hours. Managed background processes are stopped when the extension
deactivates normally.

### Execution security

General program execution supports optional Linux isolation through
Bubblewrap (`/usr/bin/bwrap`).

The user-only `bezotcorpAi.processIsolation` setting supports:

- `disabled`: ordinary execution without operating-system isolation.
- `workspace`: a read-only host filesystem, writable workspace and private
  temporary storage.
- `workspaceOffline`: workspace isolation with a separate network namespace.

Isolation is disabled by default. When enabled, execution does not fall
back to unrestricted execution if Bubblewrap is missing, initialization
fails or the operating system is unsupported.

This is primarily filesystem write isolation, not a complete confidentiality
boundary. Host files remain readable, and existing IPC endpoints or other
host interfaces may require additional restrictions. Individual protected
paths inside the writable workspace are not enforced by this isolation.

Dedicated Git tools and MCP servers retain their existing execution policies.
Some development tools may need additional writable cache locations, which
are not currently granted.

An authorized, unrestricted program may access files outside the workspace, invoke other
programs, use the network or modify files directly. Such changes do not pass
through the extension's file-version checks, write state machine or backup
pipeline. Protected-path rules and individual Git tool permissions do not
restrict the internal behavior of an external program.

Use the dedicated file and Git tools when their specific safeguards are
required. Deny program execution in the permission manager if unrestricted
external execution is not acceptable.

Process cancellation uses the shared process engine. POSIX process groups
are used where supported. Termination of every descendant is not guaranteed,
particularly on Windows or when a program creates a separate process group.

---

## MCP Integration

BezotCorp AI can connect to MCP servers configured by the user.

Each MCP tool is exposed separately and follows the extension permission system.

---

## Permissions and Safety

You stay in control of what the AI can do.

Tools can be:

- Allowed
- Confirmed before use
- Denied

Access outside the files and folders currently opened in VS Code requires explicit authorization.

Sensitive resources such as environment files, keys, Git metadata and other protected paths always require confirmation.

Critical operations require a fresh confirmation every time.

The extension also provides several autonomy levels, from read-only operation to more automatic workflows.

---

## Local-First Operation

BezotCorp AI does not require a cloud service.

With Ollama, your model and prompts can stay entirely on your machine.

You can also connect your own remote or self-hosted backend if you prefer.

---

## AI Providers

### Ollama Provider

Run local models directly on your machine.

Example:

```json
{
  "bezotcorpAi.provider": "ollama",
  "bezotcorpAi.providerUrl": "http://127.0.0.1:11434",
  "bezotcorpAi.model": "qwen2.5-coder:7b"
}
```

### Custom Backend Provider

Connect BezotCorp AI to your own backend.

```json
{
  "bezotcorpAi.provider": "customBackend",
  "bezotcorpAi.providerUrl": "http://127.0.0.1:4188",
  "bezotcorpAi.model": "custom-model"
}
```

---

## Installation

BezotCorp AI can be installed from:

- Visual Studio Marketplace
- Open VSX Registry

After installation, open the BezotCorp AI view from the VS Code activity bar.

---

## Available Commands

- `BezotCorp AI: Open Chat`
- `BezotCorp AI: Open Settings`
- `BezotCorp AI: Manage Permissions`
- `BezotCorp AI: Revoke All Permissions`
- `BezotCorp AI: Open Permission Settings`

---

## Languages

The interface is available in:

- English
- French

BezotCorp AI follows the VS Code display language.

---

## Privacy

Privacy depends on the provider you choose.

### Ollama Privacy

When Ollama runs locally:

- The model runs locally
- Prompts stay local
- Project data stays local

### Custom Backend Privacy

Data handling depends on the infrastructure you connect.

### Future BezotCorp Services Privacy

Privacy information will be documented separately before those services are made available.

---

## Development and Contributing

Want to understand the implementation or contribute to BezotCorp AI?

Start with the [documentation index — English / Français](docs/docs_index.md) for the architecture, specifications and remaining work.

The extension is written in TypeScript for VS Code.

Install dependencies:

```bash
pnpm install
```

Compile the extension:

```bash
pnpm compile
```

Contributions should preserve the explicit tool boundaries, permission model and local-first design.

---

## License

MIT License

Copyright (c) BezotCorp
