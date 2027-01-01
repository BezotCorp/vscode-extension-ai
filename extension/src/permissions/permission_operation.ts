import type { PermissionCapability } from './permission_capability';

// Project and repository operations deliberately authorize project-controlled execution,
// not a direct replacement or removal of a directory.
export type PermissionOperation = PermissionCapability | 'project' | 'repository' | 'tool';
