import type { PermissionTarget } from './permission_target';
import type { ResourceBoundary } from './resource_boundary';

export type PermissionResource = PermissionTarget & {
  boundary: ResourceBoundary;
};
