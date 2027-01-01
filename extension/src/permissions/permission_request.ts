import type { AccessRequest, PermissionOperation, PermissionTarget, ToolAccessProfile } from '.';

export type PermissionRequest = {
  tool: ToolAccessProfile;

  // What the user is asked about, in English: it is also what the model reads in the outcome of the call.
  action: string;

  // The same, in the user's language, for the dialog. Falls back to `action`.
  actionLabel?: string;

  // Filesystem resources touched by the operation.
  // Empty for tools whose resource cannot be represented as a local filesystem path.
  resources: PermissionTarget[];

  operation: PermissionOperation;

  detail?: string;

  // Additional keys of effects produced by this operation. Effects on the resources themselves are derived by the
  // security service: a tool can only add to them.
  effects?: string[];

  // Paths the operation reaches below its resources that only the tool can enumerate (for example what git would
  // stage). The security service decides which of them are protected. For delete and move it walks the tree itself.
  reaches?: string[];

  warning?: string;

  // This operation is asked about whatever the settings, modes and remembered grants say.
  mustAsk?: boolean;

  access?: AccessRequest;
};
