import type {
  AutonomyMode,
  PermissionCapability,
  PermissionRequest,
  PermissionTarget,
  ToolAccessProfile,
} from '../permissions';
import type { GuardOptions } from './guard_options';
import type { SecurityAuthorization } from './security_authorization';

export interface SecurityService {
  readonly mode: AutonomyMode;

  unavailableReason(tool: ToolAccessProfile): string | undefined;
  isProtected(path: string): boolean;

  // Policy-only check for internal, read-only preparation. It never grants permission to execute the operation.
  assertAvailable(tool: ToolAccessProfile, action: string, signal?: AbortSignal, resources?: PermissionTarget[]): void;

  authorize(request: PermissionRequest, signal?: AbortSignal): Promise<SecurityAuthorization>;
  assertReadable(
    tool: ToolAccessProfile,
    path: string,
    isDirectory: boolean,
    options?: GuardOptions,
  ): Promise<SecurityAuthorization>;
  assertPath(
    tool: ToolAccessProfile,
    capability: PermissionCapability,
    path: string,
    isDirectory?: boolean,
    options?: GuardOptions,
  ): Promise<SecurityAuthorization>;
  assertMove(
    tool: ToolAccessProfile,
    source: string,
    destination: string,
    isDirectory: boolean,
    options?: GuardOptions,
  ): Promise<SecurityAuthorization>;
}
