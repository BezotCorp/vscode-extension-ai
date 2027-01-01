import * as path from 'node:path';

import { baseEnvironment } from '../../base_environment';
import { runProcess } from '../process/run_process_common';

const CARGO_METADATA_TIMEOUT_MS = 30_000;

type CargoMetadataPackage = {
  id: string;
  name: string;
  manifest_path: string;
  source?: string | null;
};

type CargoMetadataDocument = {
  packages: CargoMetadataPackage[];
  workspace_members: string[];
  workspace_root: string;
};

export type CargoPackage = {
  id: string;
  name: string;
  manifestPath: string;
  root: string;
  workspaceMember: boolean;
};

export type CargoContext = {
  workspaceRoot: string;
  package: CargoPackage;
  localPackages: CargoPackage[];
};

export type CargoMetadataResult =
  | {
      status: 'success';
      context: CargoContext;
    }
  | {
      status: 'cancelled';
    }
  | {
      status: 'unavailable';
      message: string;
    }
  | {
      status: 'failed';
      message: string;
    };

export async function resolveCargoContext(requestedPath: string, signal?: AbortSignal): Promise<CargoMetadataResult> {
  const run = await runProcess({
    executable: 'cargo',
    args: ['metadata', '--format-version=1'],
    cwd: requestedPath,
    timeoutMs: CARGO_METADATA_TIMEOUT_MS,
    signal,
    env: baseEnvironment(['CARGO_HOME', 'RUSTUP_HOME']),
  });

  if (!run.started) {
    if (run.aborted) {
      return { status: 'cancelled' };
    }

    return {
      status: 'unavailable',
      message:
        run.spawnError?.code === 'ENOENT'
          ? 'The Rust validation backend is unavailable because cargo is not installed or not on PATH.'
          : `Cargo metadata could not start: ${run.spawnError?.message ?? 'unknown error'}`,
    };
  }

  if (run.aborted) {
    return { status: 'cancelled' };
  }

  if (run.timedOut) {
    return {
      status: 'failed',
      message: 'Cargo metadata timed out while determining the Rust project containing the requested path.',
    };
  }

  if (run.terminatedBySignal) {
    return {
      status: 'failed',
      message: `Cargo metadata was terminated by ${run.terminatedBySignal}.`,
    };
  }

  if (run.exitCode !== 0) {
    return {
      status: 'failed',
      message: run.stderr.trim() || 'Cargo could not determine the Rust project containing the requested path.',
    };
  }

  let metadata: CargoMetadataDocument;

  try {
    metadata = JSON.parse(run.stdout) as CargoMetadataDocument;
  } catch {
    return {
      status: 'failed',
      message: 'Cargo returned invalid metadata JSON.',
    };
  }

  if (
    !Array.isArray(metadata.packages) ||
    !Array.isArray(metadata.workspace_members) ||
    typeof metadata.workspace_root !== 'string'
  ) {
    return {
      status: 'failed',
      message: 'Cargo metadata did not contain the expected workspace information.',
    };
  }

  const workspaceMembers = new Set(metadata.workspace_members);

  const localPackages = metadata.packages.filter(isLocalPackage).map((candidate) => ({
    id: candidate.id,
    name: candidate.name,
    manifestPath: path.normalize(candidate.manifest_path),
    root: path.dirname(path.normalize(candidate.manifest_path)),
    workspaceMember: workspaceMembers.has(candidate.id),
  }));

  const absoluteRequestedPath = path.resolve(requestedPath);

  const containingPackages = localPackages
    .filter((candidate) => containsPath(candidate.root, absoluteRequestedPath))
    .sort((left, right) => right.root.length - left.root.length);

  const cargoPackage = containingPackages[0];

  if (!cargoPackage) {
    return {
      status: 'failed',
      message: 'Cargo found the dependency graph, but no local package contains the requested path.',
    };
  }

  return {
    status: 'success',
    context: {
      workspaceRoot: path.normalize(metadata.workspace_root),
      package: cargoPackage,
      localPackages,
    },
  };
}

function isLocalPackage(candidate: CargoMetadataPackage): boolean {
  return (
    typeof candidate.id === 'string' &&
    typeof candidate.name === 'string' &&
    typeof candidate.manifest_path === 'string' &&
    (candidate.source === undefined || candidate.source === null)
  );
}

function containsPath(parent: string, child: string): boolean {
  const relative = path.relative(path.normalize(parent), path.normalize(child));

  return (
    relative === '' || (!(relative === '..' || relative.startsWith(`..${path.sep}`)) && !path.isAbsolute(relative))
  );
}
