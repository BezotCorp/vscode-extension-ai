import * as fs from 'node:fs/promises';
import * as path from 'node:path';

export type NodePackageManager = 'npm' | 'pnpm';

export type NodePackage = {
  name: string;
  root: string;
  manifestPath: string;
  scripts: Record<string, string>;
};

export type NodeContext = {
  packageManager: NodePackageManager;
  package: NodePackage;
  workspaceRoot: string;
};

export type NodeContextResult =
  | {
      status: 'success';
      context: NodeContext;
    }
  | {
      status: 'failed';
      message: string;
    };

type PackageDocument = {
  name?: unknown;
  packageManager?: unknown;
  scripts?: unknown;
};

const CHECK_SCRIPT_NAMES = ['check', 'typecheck', 'type-check'] as const;

export async function resolveNodeContext(requestedPath: string, boundaryRoot: string): Promise<NodeContextResult> {
  const absolute = path.resolve(requestedPath);
  const boundary = path.resolve(boundaryRoot);

  if (!containsPath(boundary, absolute)) {
    return {
      status: 'failed',
      message: 'The requested path is outside the current workspace boundary.',
    };
  }

  const start = await directoryForLookup(absolute);
  const manifestPath = await findUp(start, 'package.json', boundary);

  if (!manifestPath) {
    return {
      status: 'failed',
      message: 'No package.json contains the requested path.',
    };
  }

  return resolveNodeManifest(manifestPath, absolute, boundary);
}

export async function resolveNodeManifest(
  manifestPath: string,
  requestedPath: string,
  boundaryRoot: string,
): Promise<NodeContextResult> {
  let document: PackageDocument;

  try {
    document = JSON.parse(await fs.readFile(manifestPath, 'utf8')) as PackageDocument;
  } catch (error) {
    return {
      status: 'failed',
      message: `Could not read ${manifestPath}: ${error instanceof Error ? error.message : String(error)}`,
    };
  }

  const packageRoot = path.dirname(manifestPath);
  const absolute = path.resolve(requestedPath);
  const boundary = path.resolve(boundaryRoot);

  if (!containsPath(boundary, packageRoot)) {
    return {
      status: 'failed',
      message: `The Node package at "${packageRoot}" is outside the current workspace boundary.`,
    };
  }

  if (!containsPath(packageRoot, absolute) && !containsPath(absolute, packageRoot)) {
    return {
      status: 'failed',
      message: `The Node package at "${packageRoot}" does not intersect the requested path.`,
    };
  }

  const scripts = readScripts(document.scripts);
  const manager = await resolvePackageManager(packageRoot, document.packageManager, boundary);

  if (manager.status !== 'success') {
    return manager;
  }

  return {
    status: 'success',
    context: {
      packageManager: manager.packageManager,
      workspaceRoot: manager.workspaceRoot,
      package: {
        name: typeof document.name === 'string' && document.name.trim() ? document.name : path.basename(packageRoot),
        root: packageRoot,
        manifestPath,
        scripts,
      },
    },
  };
}

export function nodeCheckScript(context: NodeContext): string | undefined {
  for (const name of CHECK_SCRIPT_NAMES) {
    if (context.package.scripts[name]) {
      return name;
    }
  }

  const compile = context.package.scripts.compile;

  if (compile && isTypeScriptCompilerScript(compile)) {
    return 'compile';
  }

  return undefined;
}

export function nodeTestScript(context: NodeContext): string | undefined {
  return context.package.scripts.test ? 'test' : undefined;
}

export function isNodeSourcePath(value: string): boolean {
  const extension = path.extname(value).toLowerCase();

  return ['.js', '.jsx', '.mjs', '.cjs', '.ts', '.tsx', '.mts', '.cts', '.json'].includes(extension);
}

async function resolvePackageManager(
  packageRoot: string,
  declared: unknown,
  boundaryRoot: string,
): Promise<
  | {
      status: 'success';
      packageManager: NodePackageManager;
      workspaceRoot: string;
    }
  | {
      status: 'failed';
      message: string;
    }
> {
  const declaredManager = parseDeclaredPackageManager(declared);

  if (declaredManager) {
    const workspaceRoot = await findManagerRoot(packageRoot, declaredManager, boundaryRoot);

    return {
      status: 'success',
      packageManager: declaredManager,
      workspaceRoot,
    };
  }

  let current = packageRoot;

  while (true) {
    const pnpmWorkspace = await exists(path.join(current, 'pnpm-workspace.yaml'));
    const pnpmLock = await exists(path.join(current, 'pnpm-lock.yaml'));
    const npmLock = await exists(path.join(current, 'package-lock.json'));

    const managers = new Set<NodePackageManager>();

    if (pnpmWorkspace || pnpmLock) {
      managers.add('pnpm');
    }

    if (npmLock) {
      managers.add('npm');
    }

    if (managers.size > 1) {
      return {
        status: 'failed',
        message: `The Node package has conflicting npm/pnpm package-manager signals at "${current}", so no backend was selected.`,
      };
    }

    if (managers.size === 1) {
      return {
        status: 'success',
        packageManager: [...managers][0],
        workspaceRoot: current,
      };
    }

    if (samePath(current, boundaryRoot)) {
      break;
    }

    const parent = path.dirname(current);

    if (parent === current || !containsPath(boundaryRoot, parent)) {
      break;
    }

    current = parent;
  }

  return {
    status: 'failed',
    message:
      'A Node package was found, but its package manager cannot be determined inside the current workspace. Declare packageManager or add a pnpm/npm lockfile.',
  };
}

async function findManagerRoot(
  packageRoot: string,
  manager: NodePackageManager,
  boundaryRoot: string,
): Promise<string> {
  let current = packageRoot;
  let best = packageRoot;

  while (true) {
    if (manager === 'pnpm' && (await exists(path.join(current, 'pnpm-workspace.yaml')))) {
      return current;
    }

    if (manager === 'pnpm' && (await exists(path.join(current, 'pnpm-lock.yaml')))) {
      best = current;
    }

    if (manager === 'npm' && (await exists(path.join(current, 'package-lock.json')))) {
      best = current;
    }

    if (samePath(current, boundaryRoot)) {
      return best;
    }

    const parent = path.dirname(current);

    if (parent === current || !containsPath(boundaryRoot, parent)) {
      return best;
    }

    current = parent;
  }
}

function parseDeclaredPackageManager(value: unknown): NodePackageManager | undefined {
  if (typeof value !== 'string') {
    return undefined;
  }

  const name = value.split('@', 1)[0];

  return name === 'npm' || name === 'pnpm' ? name : undefined;
}

function readScripts(value: unknown): Record<string, string> {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    return {};
  }

  const scripts: Record<string, string> = {};

  for (const [name, command] of Object.entries(value)) {
    if (typeof command === 'string' && command.trim()) {
      scripts[name] = command;
    }
  }

  return scripts;
}

function isTypeScriptCompilerScript(command: string): boolean {
  const normalized = command.trim();

  return /^tsc(?:\s|$)/.test(normalized) || /^tsc\.cmd(?:\s|$)/i.test(normalized);
}

async function directoryForLookup(value: string): Promise<string> {
  try {
    const stat = await fs.stat(value);

    return stat.isDirectory() ? value : path.dirname(value);
  } catch {
    return path.dirname(value);
  }
}

async function findUp(start: string, name: string, boundaryRoot: string): Promise<string | undefined> {
  let current = start;

  while (true) {
    const candidate = path.join(current, name);

    if (await exists(candidate)) {
      return candidate;
    }

    if (samePath(current, boundaryRoot)) {
      return undefined;
    }

    const parent = path.dirname(current);

    if (parent === current || !containsPath(boundaryRoot, parent)) {
      return undefined;
    }

    current = parent;
  }
}

async function exists(value: string): Promise<boolean> {
  try {
    await fs.access(value);
    return true;
  } catch {
    return false;
  }
}

function containsPath(parent: string, child: string): boolean {
  const relative = path.relative(path.normalize(parent), path.normalize(child));

  return (
    relative === '' || (!(relative === '..' || relative.startsWith(`..${path.sep}`)) && !path.isAbsolute(relative))
  );
}

function samePath(left: string, right: string): boolean {
  return path.normalize(left) === path.normalize(right);
}
