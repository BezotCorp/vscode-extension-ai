import type { AccessLevel } from './access_level';
import type { AccessRequest } from './access_request';
import type { PermissionRequest } from './permission_request';
import type { PermissionResource } from './permission_resource';

// Internal to the security implementation: tools cannot provide these decisions.
export type ResolvedPermissionRequest = Omit<PermissionRequest, 'resources' | 'access'> & {
  resources: PermissionResource[];
  // The protected-resource pattern that applies to a resource, or to something the operation reaches below one.
  protection: { pattern: string; path: string }[];
  access?: {
    required: AccessLevel;
    announced?: AccessRequest;
    whyCritical?: string;
  };
};
