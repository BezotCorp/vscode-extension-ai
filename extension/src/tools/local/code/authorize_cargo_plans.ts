import type { ToolAccessProfile } from '../../../permissions';
import type { SecurityAuthorization } from '../../security_authorization';
import type { SecurityService } from '../../security_service';
import type { CodePathPlan } from './code_path_plan';

export async function authorizeCargoPlans(
  security: SecurityService,
  tool: ToolAccessProfile,
  plans: readonly CodePathPlan[],
  action: string,
  detail: string,
  signal?: AbortSignal,
): Promise<SecurityAuthorization | undefined> {
  const resources = plans.flatMap((plan) => {
    if (plan.kind !== 'rust') {
      return [];
    }

    const target = { path: plan.absolute, isDirectory: plan.isDirectory };

    return plan.packageRoot === undefined || plan.packageRoot === plan.absolute
      ? [target]
      : [target, { path: plan.packageRoot, isDirectory: true }];
  });

  if (resources.length === 0) {
    return;
  }

  return security.authorize(
    {
      tool,
      action,
      detail,
      operation: 'project',
      resources: [...new Map(resources.map((resource) => [resource.path, resource])).values()],
    },
    signal,
  );
}
