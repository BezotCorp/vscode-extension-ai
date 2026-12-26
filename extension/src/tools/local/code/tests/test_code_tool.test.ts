import * as fs from 'node:fs/promises';
import * as os from 'node:os';
import * as path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('vscode', async () => (await import('../../../tests/support/fake_vscode')).fakeVscode);

import { openFolder } from '../../../tests/support/fake_vscode';
import type { ToolAccessGuard } from '../../../tool_access_guard';
import type { ToolExecutionResult } from '../../../tool_execution_result';
import { TestCodeTool } from '../test_code_tool';

const guard = {
  authorize: vi.fn(async (..._args: unknown[]) => undefined),
};

const asGuard = () => guard as unknown as ToolAccessGuard;

type TestResult = {
  requestedPaths: string[];
  executionScope: string;
  status: 'passed' | 'failed';
  failedTests: {
    name: string;
    output?: string;
  }[];
  diagnostics: {
    path: string;
    severity: string;
    message: string;
  }[];
  message: string;
};

let base: string;
let app: string;

const write = async (target: string, content: string) => {
  await fs.mkdir(path.dirname(target), { recursive: true });
  await fs.writeFile(target, content);
};

const results = (result: ToolExecutionResult): TestResult[] => (result.details?.results ?? []) as TestResult[];

const createPackage = async (root: string, name: string, source: string, tests = '') => {
  await write(
    path.join(root, 'Cargo.toml'),
    `[package]
name = "${name}"
version = "0.1.0"
edition = "2024"
`,
  );

  await write(
    path.join(root, 'src', 'lib.rs'),
    `${source}
${tests}`,
  );
};

describe('TestCodeTool', () => {
  beforeEach(async () => {
    base = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'bezotcorp-test-code-')));
    app = path.join(base, 'app');

    await createPackage(
      app,
      'test-code-app',
      'pub fn value() -> u32 { 42 }',
      `
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_is_42() {
        assert_eq!(value(), 42);
    }
}
`,
    );

    openFolder(app);
    guard.authorize.mockClear();
  });

  afterEach(async () => {
    await fs.rm(base, { recursive: true, force: true });
  });

  it('follows the tool permission convention for project-controlled execution', () => {
    const tool = new TestCodeTool(asGuard());

    expect(tool).toMatchObject({
      permissionDefault: 'ask',
      requiresTrust: true,
      readOnlyCompatible: false,
    });
  });

  it('tests the containing Cargo package for a requested Rust file', async () => {
    const result = await new TestCodeTool(asGuard()).execute({
      paths: ['src/lib.rs'],
    });

    expect(result.status).toBe('success');
    expect(results(result)).toMatchObject([
      {
        requestedPaths: [path.join(app, 'src', 'lib.rs')],
        executionScope: '.',
        status: 'passed',
        failedTests: [],
        diagnostics: [],
      },
    ]);
    expect(results(result)[0]?.message).toContain('does not provide a reliable source-file-to-test mapping');
    expect(guard.authorize).toHaveBeenCalledOnce();
  }, 60_000);

  it('reports failed Rust tests by name', async () => {
    await createPackage(
      app,
      'test-code-app',
      'pub fn value() -> u32 { 42 }',
      `
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_is_wrong() {
        assert_eq!(value(), 7);
    }
}
`,
    );

    const result = await new TestCodeTool(asGuard()).execute({
      paths: ['src/lib.rs'],
    });
    const tested = results(result)[0];

    expect(result.status).toBe('success');
    expect(tested?.status).toBe('failed');
    expect(tested?.failedTests).toHaveLength(1);
    expect(tested?.failedTests[0]?.name).toBe('tests::value_is_wrong');
    expect(tested?.failedTests[0]?.output).toContain('assertion');
    expect(tested?.failedTests[0]?.output).toContain('left: 42');
    expect(tested?.failedTests[0]?.output).toContain('right: 7');
    expect(tested?.message).toContain('1 test(s) failed');
  }, 60_000);

  it('continues across test targets after an earlier target fails', async () => {
    await write(
      path.join(app, 'tests', 'first.rs'),
      `#[test]
fn first_fails() {
    assert_eq!(1, 2);
}
`,
    );
    await write(
      path.join(app, 'tests', 'second.rs'),
      `#[test]
fn second_fails() {
    assert_eq!(3, 4);
}
`,
    );

    const result = await new TestCodeTool(asGuard()).execute({
      paths: ['src/lib.rs'],
    });
    const tested = results(result)[0];
    const failedNames = tested?.failedTests.map((failedTest) => failedTest.name) ?? [];

    expect(result.status).toBe('success');
    expect(tested?.status).toBe('failed');
    expect(failedNames).toContain('first_fails');
    expect(failedNames).toContain('second_fails');
  }, 60_000);

  it('reports compilation diagnostics when tests cannot compile', async () => {
    await createPackage(app, 'test-code-app', 'pub fn value() -> u32 { "wrong" }');

    const result = await new TestCodeTool(asGuard()).execute({
      paths: ['src/lib.rs'],
    });
    const tested = results(result)[0];

    expect(result.status).toBe('success');
    expect(tested?.status).toBe('failed');
    expect(tested?.failedTests).toEqual([]);
    expect(tested?.diagnostics.some((diagnostic) => diagnostic.severity === 'error')).toBe(true);
    expect(tested?.diagnostics[0]?.path).toBe(path.join(app, 'src', 'lib.rs'));
  }, 60_000);

  it('groups multiple requested files from one package into one test scope', async () => {
    await write(path.join(app, 'src', 'other.rs'), 'pub fn other() -> u32 { 7 }\n');
    await write(
      path.join(app, 'src', 'lib.rs'),
      `mod other;

pub fn value() -> u32 {
    other::other()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_is_7() {
        assert_eq!(value(), 7);
    }
}
`,
    );

    const result = await new TestCodeTool(asGuard()).execute({
      paths: ['src/lib.rs', 'src/other.rs'],
    });

    expect(result.status).toBe('success');
    expect(results(result)).toHaveLength(1);
    expect(results(result)[0]).toMatchObject({
      status: 'passed',
      executionScope: '.',
      requestedPaths: [path.join(app, 'src', 'lib.rs'), path.join(app, 'src', 'other.rs')],
    });
    expect(guard.authorize).toHaveBeenCalledOnce();
  }, 60_000);

  it('keeps different workspace packages as separate test scopes', async () => {
    const workspace = path.join(base, 'workspace');
    const first = path.join(workspace, 'first');
    const second = path.join(workspace, 'second');

    await write(
      path.join(workspace, 'Cargo.toml'),
      `[workspace]
members = ["first", "second"]
resolver = "3"
`,
    );

    await createPackage(
      first,
      'first',
      'pub fn first() -> u32 { 1 }',
      `
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_passes() {
        assert_eq!(first(), 1);
    }
}
`,
    );

    await createPackage(
      second,
      'second',
      'pub fn second() -> u32 { 2 }',
      `
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_passes() {
        assert_eq!(second(), 2);
    }
}
`,
    );

    openFolder(workspace);

    const result = await new TestCodeTool(asGuard()).execute({
      paths: ['first/src/lib.rs', 'second/src/lib.rs'],
    });

    expect(result.status).toBe('success');
    expect(results(result)).toHaveLength(2);
    expect(results(result).map((entry) => entry.executionScope)).toEqual(['first', 'second']);
    expect(results(result).map((entry) => entry.status)).toEqual(['passed', 'passed']);
    expect(guard.authorize).toHaveBeenCalledTimes(2);
  }, 60_000);

  it('rejects unsupported files before asking permission or running tests', async () => {
    await write(path.join(app, 'README.md'), '# test\n');

    const result = await new TestCodeTool(asGuard()).execute({
      paths: ['README.md'],
    });

    expect(result).toMatchObject({
      status: 'error',
      reason: 'project_detection_failed',
      executed: false,
    });
    expect(result.message).toContain('not a supported Rust or Node source file');
    expect(guard.authorize).not.toHaveBeenCalled();
  });

  it('deduplicates repeated requested paths', async () => {
    const result = await new TestCodeTool(asGuard()).execute({
      paths: ['src/lib.rs', 'src/lib.rs'],
    });

    expect(result.status).toBe('success');
    expect(results(result)).toHaveLength(1);
    expect(results(result)[0]?.requestedPaths).toHaveLength(1);
    expect(guard.authorize).toHaveBeenCalledOnce();
  }, 60_000);
});
