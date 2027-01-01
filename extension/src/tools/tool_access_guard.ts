import * as vscode from 'vscode';
import { t } from '../i18n';
import {
  type AccessRequest,
  type AutonomyMode,
  contentEffect,
  isProtectedResource,
  type PermissionCapability,
  PermissionError,
  type PermissionOperation,
  type PermissionRequest,
  type PermissionStore,
  type PermissionTarget,
  removalEffect,
  sanitizeForPrompt,
  type ToolAccessProfile,
} from '../permissions';
import type { PermissionResource } from '../permissions/permission_resource';
import type { ResolvedPermissionRequest } from '../permissions/resolved_permission_request';
import type { ResourceBoundary } from '../permissions/resource_boundary';
import {
  describeCriticalPath,
  parseResourceUri,
  type ResolvedPath,
  resolvePath,
  resourcePath,
  type StructuralWorkspace,
} from '../workspace';
import type { GuardOptions } from './guard_options';
import { protectedTreeEntries } from './local/filesystem/protected_tree_entry';
import type { SecurityAuthorization } from './security_authorization';
import type { SecurityService } from './security_service';
import { MAX_DETAIL_LINE_CHARS, MAX_DETAIL_LINES } from './tool_dialog_limits';
import { ACTION_LABELS, buttons, CRITICAL_REASON_KEYS, LIFETIME_FOR_MODEL } from './tool_dialog_texts';

function criticalReasonForUser(why: string | undefined): string {
  const key = why === undefined ? undefined : CRITICAL_REASON_KEYS[why];

  return key ? t(key) : (why ?? '');
}

const MUTATIONS: ReadonlySet<PermissionOperation> = new Set(['create', 'write', 'delete', 'move']);

type Concern =
  | { kind: 'critical' }
  | { kind: 'protected'; pattern: string }
  | { kind: 'outside'; resources: PermissionResource[] }
  | { kind: 'tool'; explicitAsk: boolean }
  | { kind: 'mustAsk' };

type EffectSource = Pick<PermissionRequest, 'tool' | 'resources' | 'effects'> & {
  operation?: PermissionOperation;
};

// Tool permission and filesystem-resource permission are separate.
//
// The folders explicitly opened in the current VS Code window are the implicit
// filesystem perimeter. A Cargo/pnpm/Node workspace detected around them is only
// structural information: it never grants access by itself.
//
// A user may explicitly grant one tool access to an exact resource, a directory
// or a detected structural workspace for the current session or all sessions.
//
// Protected and critical resources never inherit remembered resource grants.
export class ToolAccessGuard implements SecurityService {
  private readonly refusedEffects = new Map<string, string>();

  constructor(
    private readonly store: PermissionStore,
    private readonly getMode: () => AutonomyMode,
  ) {}

  get mode(): AutonomyMode {
    return this.getMode();
  }

  async assertReadable(
    tool: ToolAccessProfile,
    fsPath: string,
    isDirectory: boolean,
    options: GuardOptions = {},
  ): Promise<SecurityAuthorization> {
    return this.assertPath(tool, 'read', fsPath, isDirectory, options);
  }

  async assertPath(
    tool: ToolAccessProfile,
    capability: PermissionCapability,
    fsPath: string,
    isDirectory = false,
    options: GuardOptions = {},
  ): Promise<SecurityAuthorization> {
    const directory = await isDirectoryOnDisk(fsPath, isDirectory);
    const kind = directory ? 'folder' : 'file';

    return this.authorize(
      {
        tool,
        action: `${ACTION_LABELS[capability]} ${kind} ${sanitizeForPrompt(fsPath)}`,
        actionLabel: t(`action.${capability}.${kind}`, { path: sanitizeForPrompt(fsPath) }),
        resources: [{ path: fsPath, isDirectory: directory }],
        operation: capability,
        detail: options.detail,
        effects: options.effects,
        access: options.access,
      },
      options.signal,
    );
  }

  async assertMove(
    tool: ToolAccessProfile,
    source: string,
    destination: string,
    isDirectory: boolean,
    options: GuardOptions = {},
  ): Promise<SecurityAuthorization> {
    const directory = await isDirectoryOnDisk(source, isDirectory);
    const kind = directory ? 'folder' : 'file';

    return this.authorize(
      {
        tool,
        action: `move ${kind} ${sanitizeForPrompt(source)}`,
        actionLabel: t(`action.move.${kind}`, { path: sanitizeForPrompt(source) }),
        resources: [
          { path: source, isDirectory: directory },
          { path: destination, isDirectory: directory },
        ],
        operation: 'move',
        detail: [t('detail.destination', { path: sanitizeForPrompt(destination) }), options.detail]
          .filter(Boolean)
          .join('\n'),
        effects: options.effects,
        access: options.access,
      },
      options.signal,
    );
  }

  private permissionResource(resolved: ResolvedPath, isDirectory: boolean): PermissionResource {
    const fsPath = resourcePath(resolved.uri);
    const boundary: ResourceBoundary = resolved.insideCurrentWindow
      ? {
          kind: 'currentWindow',
          root: resolved.currentWindowRoot ? resourcePath(resolved.currentWindowRoot) : fsPath,
        }
      : resolved.structuralWorkspace
        ? { kind: 'structuralWorkspace', workspace: resolved.structuralWorkspace }
        : { kind: 'external' };

    return { path: fsPath, isDirectory, boundary };
  }

  private accessFor(
    operation: PermissionOperation,
    paths: ResolvedPath[],
    announced?: AccessRequest,
  ): NonNullable<ResolvedPermissionRequest['access']> {
    const whyCritical = MUTATIONS.has(operation)
      ? paths.map(describeCriticalPath).find((why) => why !== undefined)
      : undefined;

    if (whyCritical !== undefined) {
      return { required: 'critical', announced, whyCritical };
    }

    return {
      required: paths.every((candidate) => candidate.insideCurrentWindow) ? 'normal' : 'elevated',
      announced,
    };
  }

  // Everything the decision depends on, established from the filesystem and the current settings. Nothing a tool
  // claims about a resource is taken on trust.
  private async classify(request: PermissionRequest, signal?: AbortSignal): Promise<ResolvedPermissionRequest> {
    const paths: ResolvedPath[] = [];
    const resources: PermissionResource[] = [];

    for (const target of request.resources) {
      const resolved = await resolvePath(target.path);

      // A tool will execute on the path it selected. Never authorize a different target.
      if (resourcePath(resolved.uri) !== target.path) {
        throw new PermissionError(
          'policy',
          'resource_changed',
          'The selected resource changed before authorization completed. Nothing was executed. Resolve it again.',
          target.path,
        );
      }

      paths.push(resolved);
      resources.push(
        this.permissionResource(resolved, await isDirectoryOnDisk(target.path, target.isDirectory, resolved.uri)),
      );
    }

    return {
      ...request,
      resources,
      protection: await this.protectionFor(request, paths, resources, signal),
      access: this.accessFor(request.operation, paths, request.access),
    };
  }

  private async protectionFor(
    request: PermissionRequest,
    paths: ResolvedPath[],
    resources: PermissionResource[],
    signal?: AbortSignal,
  ): Promise<ResolvedPermissionRequest['protection']> {
    const protectedPaths = new Map<string, string>();
    const inspect = (candidate: string): void => {
      const pattern = isProtectedResource(candidate);

      if (pattern !== undefined) {
        protectedPaths.set(candidate, pattern);
      }
    };

    for (const candidate of [...resources.map((resource) => resource.path), ...(request.reaches ?? [])]) {
      inspect(candidate);
    }

    if (
      (request.operation === 'delete' || request.operation === 'move') &&
      resources[0]?.isDirectory &&
      !resources.some((resource) => protectedPaths.has(resource.path))
    ) {
      for await (const entry of protectedTreeEntries(
        paths[0].uri,
        (candidate) => this.isProtected(candidate),
        signal,
        request.operation === 'move' ? paths[1]?.uri : undefined,
      )) {
        inspect(resourcePath(entry.source));

        if (entry.destination) {
          inspect(resourcePath(entry.destination));
        }
      }
    }

    return [...protectedPaths]
      .sort(([left], [right]) => (left < right ? -1 : left > right ? 1 : 0))
      .map(([path, pattern]) => ({ path, pattern }));
  }

  unavailableReason(tool: ToolAccessProfile): string | undefined {
    if (tool.requiresTrust && !vscode.workspace.isTrusted) {
      return 'the workspace is not trusted';
    }

    if (this.getMode() === 'readOnly' && !tool.readOnlyCompatible) {
      return 'the autonomy mode is read-only';
    }

    return this.store.resolve(tool.permissionKey ?? tool.id)?.policy === 'deny'
      ? 'denied by the user in the permission settings'
      : undefined;
  }

  isProtected(fsPath: string): boolean {
    return isProtectedResource(fsPath) !== undefined;
  }

  private assertPolicy(request: Pick<PermissionRequest, 'tool' | 'action' | 'resources'>): void {
    const tool = request.tool;

    const key = tool.permissionKey ?? tool.id;

    const mode = this.getMode();

    const firstResource = request.resources[0]?.path;

    if (tool.requiresTrust && !vscode.workspace.isTrusted) {
      throw new PermissionError(
        'policy',
        'workspace_untrusted',
        `The workspace is not trusted, so ${tool.name} cannot be used. Nothing was executed.`,
        firstResource,
      );
    }

    const decision = this.store.resolve(key);

    if (decision?.policy === 'deny') {
      throw new PermissionError(
        'policy',
        'denied_by_policy',
        `${tool.name} is denied in the permission settings (${LIFETIME_FOR_MODEL[decision.lifetime]}). Nothing was executed. Do not try to reach the same effect another way; tell the user it is not allowed.`,
        firstResource,
        {
          lifetime: decision.lifetime,
        },
      );
    }

    if (mode === 'readOnly' && !tool.readOnlyCompatible) {
      throw new PermissionError(
        'policy',
        'read_only_mode',
        `Autonomy mode is read-only: ${tool.name} cannot ${request.action}. Nothing was executed.`,
        firstResource,
      );
    }
  }

  assertAvailable(
    tool: ToolAccessProfile,
    action: string,
    signal?: AbortSignal,
    resources: PermissionTarget[] = [],
  ): void {
    const request = { tool, action, resources };

    this.assertPolicy(request);
    this.assertNotRefusedEarlier(request);

    if (signal?.aborted) {
      throw cancelledWhileWaiting(request);
    }
  }

  async authorize(request: PermissionRequest, signal?: AbortSignal): Promise<SecurityAuthorization> {
    this.assertPolicy(request);

    if (signal?.aborted) {
      throw cancelledWhileWaiting(request);
    }

    const mutatesThroughReader = request.tool.readOnlyCompatible && MUTATIONS.has(request.operation);

    if ((request.operation === 'tool') !== (request.resources.length === 0) || mutatesThroughReader) {
      throw new PermissionError(
        'policy',
        'invalid_permission_scope',
        'Invalid permission scope. Nothing was executed.',
      );
    }

    const classified = await this.classify(request, signal);
    const standing = await this.decide(classified, signal);
    const scope = scopeOf(classified);

    const revalidate = async () => {
      // A modal or a project preparation step may outlive the selected window, a protection or a permission.
      const current = await this.classify(request, signal);

      if (scopeOf(current) !== scope) {
        throw new PermissionError(
          'policy',
          'resource_changed',
          'The permission scope changed before the operation could run. Nothing was executed.',
          request.resources[0]?.path,
        );
      }

      this.assertPolicy(request);
      this.assertNotRefusedEarlier(current);

      if (standing && this.concern(current) !== undefined) {
        throw new PermissionError(
          'policy',
          'permission_revoked',
          'The permission this operation relied on no longer applies. Nothing was executed.',
          request.resources[0]?.path,
        );
      }

      if (signal?.aborted) {
        throw cancelledWhileWaiting(request);
      }
    };

    await revalidate();

    return { revalidate };
  }

  // Why the user has to be asked, or nothing when a setting, a mode or a remembered grant already allows the request.
  private concern(request: ResolvedPermissionRequest): Concern | undefined {
    if (request.access?.required === 'critical') {
      return { kind: 'critical' };
    }

    if (request.protection.length > 0) {
      return { kind: 'protected', pattern: [...new Set(request.protection.map(({ pattern }) => pattern))].join(', ') };
    }

    if (request.mustAsk) {
      return { kind: 'mustAsk' };
    }

    const key = request.tool.permissionKey ?? request.tool.id;
    const decision = this.store.resolve(key);
    const explicitAsk = decision?.policy === 'ask';
    const outside = request.resources.filter((resource) => resource.boundary.kind !== 'currentWindow');

    if (outside.length > 0) {
      const ungranted = outside.filter((resource) => this.store.isResourceAllowed(key, resource.path) === undefined);

      if (ungranted.length > 0) {
        return { kind: 'outside', resources: ungranted };
      }

      // A remembered resource grant is already a specific authorization for
      // this tool + resource. Only an explicit "ask every time" overrides it.
      if (!explicitAsk) {
        return undefined;
      }
    }

    const mode = this.getMode();

    if ((decision?.policy ?? request.tool.permissionDefault) === 'allow' || (mode === 'auto' && !explicitAsk)) {
      return undefined;
    }

    // acceptEdits covers file changes only: a tool that edits files still asks before running commands.
    if (mode === 'acceptEdits' && request.tool.editsFiles && MUTATIONS.has(request.operation) && !explicitAsk) {
      return undefined;
    }

    return { kind: 'tool', explicitAsk };
  }

  // Obtains the decision. True when it rests on a standing permission, which can later be withdrawn; false when the
  // user allowed this one operation.
  private async decide(request: ResolvedPermissionRequest, signal?: AbortSignal): Promise<boolean> {
    this.assertPolicy(request);
    this.assertNotRefusedEarlier(request);

    const concern = this.concern(request);

    if (concern === undefined) {
      return true;
    }

    const once = [buttons.allowOnce, buttons.deny];
    const key = request.tool.permissionKey ?? request.tool.id;

    switch (concern.kind) {
      case 'critical':
        this.assertCriticalJustified(request);
        await this.ask(request, t('dialog.reason.critical'), once, signal);
        return false;
      case 'protected':
        await this.ask(request, t('dialog.reason.protected', { pattern: concern.pattern }), once, signal);
        return false;
      case 'mustAsk':
        await this.ask(request, undefined, once, signal);
        return false;
      case 'outside':
        await this.askResourceAccess(request, key, concern.resources, signal);
        break;
      case 'tool': {
        const answer = await this.ask(
          request,
          concern.explicitAsk ? t('dialog.reason.askEvery', { tool: request.tool.name }) : undefined,
          [buttons.allowOnce, buttons.allowToolCurrentSession, buttons.allowToolAllSessions, buttons.deny],
          signal,
        );

        if (answer.choice === buttons.allowToolCurrentSession) {
          await this.store.set(key, 'allow', 'currentSession');
        }

        if (answer.choice === buttons.allowToolAllSessions) {
          await this.store.set(key, 'allow', 'allSessions');
        }
      }
    }

    return this.concern(request) === undefined;
  }

  private async askResourceAccess(
    request: ResolvedPermissionRequest,
    toolId: string,
    resources: ResolvedPermissionRequest['resources'],
    signal?: AbortSignal,
  ): Promise<void> {
    const structural = commonStructuralWorkspace(resources);

    const reason = structural
      ? t('dialog.reason.structural', {
          kind: structural.kind,
          root: resourcePath(structural.root),
        })
      : t('dialog.reason.outside');

    const choices = [
      buttons.allowOnce,
      buttons.allowResourcesCurrentSession,
      buttons.allowResourcesAllSessions,
      ...(structural ? [buttons.allowWorkspaceCurrentSession, buttons.allowWorkspaceAllSessions] : []),
      buttons.deny,
    ];

    const answer = await this.ask(request, reason, choices, signal);

    if (answer.choice === buttons.allowResourcesCurrentSession || answer.choice === buttons.allowResourcesAllSessions) {
      const lifetime = answer.choice === buttons.allowResourcesCurrentSession ? 'currentSession' : 'allSessions';

      for (const resource of resources) {
        await this.store.allowResource(toolId, resource.path, resource.isDirectory ? 'directory' : 'exact', lifetime);
      }

      return;
    }

    if (
      structural &&
      (answer.choice === buttons.allowWorkspaceCurrentSession || answer.choice === buttons.allowWorkspaceAllSessions)
    ) {
      await this.store.allowResource(
        toolId,
        resourcePath(structural.root),
        'structuralWorkspace',
        answer.choice === buttons.allowWorkspaceCurrentSession ? 'currentSession' : 'allSessions',
      );
    }
  }

  private assertCriticalJustified(request: ResolvedPermissionRequest): void {
    const announced = request.access?.announced;

    const reason = announced?.kind === 'critical' ? announced.reason.trim() : '';

    if (reason) {
      return;
    }

    throw new PermissionError(
      'policy',
      'critical_justification_required',
      `This operation targets a critical location (${request.access?.whyCritical ?? 'critical'}): ${request.action}. Nothing was executed. You need to call this tool again with access={"kind":"critical","reason":"<your technical justification>"}. The user will be asked to approve or deny the operation only if you use the tool.`,
      request.resources[0]?.path,
      {
        requiredAccess: 'critical',

        whyCritical: request.access?.whyCritical,

        correctableByTheModel: true,
      },
    );
  }

  private effectsOf(request: EffectSource): string[] {
    const key = request.tool.permissionKey ?? request.tool.id;
    const declared = request.effects?.length
      ? request.effects
      : request.resources.length === 0
        ? [`tool:${key}`]
        : request.resources.map((resource) => `tool:${key}:${resource.path}`);

    return [...new Set([...declared, ...resourceEffects(request.operation, request.resources)])];
  }

  private assertNotRefusedEarlier(request: EffectSource & Pick<PermissionRequest, 'action'>): void {
    const earlier = this.effectsOf(request).find((effect) => this.refusedEffects.has(effect));

    if (earlier === undefined) {
      return;
    }

    throw new PermissionError(
      'user_refused',
      'user_refused',
      `The user already explicitly refused this effect earlier in this turn (${this.refusedEffects.get(earlier)}). Nothing was executed. Do not retry it or reach the same effect another way; ask the user instead.`,
      request.resources[0]?.path,
      {
        enforcedFromEarlierRefusal: true,
      },
    );
  }

  private async ask(
    request: ResolvedPermissionRequest,
    reason: string | undefined,
    choices: string[],
    signal?: AbortSignal,
  ): Promise<{
    choice: string;
    feedback?: string;
  }> {
    if (signal?.aborted) {
      throw cancelledWhileWaiting(request);
    }

    const critical = request.access?.required === 'critical';

    const announced = request.access?.announced;

    const shownAction = request.actionLabel ?? request.action;

    const detail = [
      critical ? t('dialog.critical') : undefined,

      t('dialog.tool', {
        tool: `${request.tool.name} (${request.tool.permissionKey ?? request.tool.id})`,
      }),

      critical ? t('dialog.action', { action: shownAction }) : undefined,

      request.resources.length > 0
        ? t('dialog.target', {
            target: request.resources.map((resource) => sanitizeForPrompt(resource.path)).join(' -> '),
          })
        : undefined,

      critical
        ? t('dialog.whyCritical', {
            reason: criticalReasonForUser(request.access?.whyCritical),
          })
        : undefined,

      critical && announced?.kind === 'critical'
        ? t('dialog.aiReason', {
            reason: sanitizeForPrompt(announced.reason, 500),
          })
        : undefined,

      request.detail ? formatDetail(request.detail) : undefined,

      request.protection.length > 0
        ? formatDetail(
            request.protection
              .filter(({ path }) => !request.resources.some((resource) => resource.path === path))
              .map(({ path }) => t('detail.protectedInside', { path: sanitizeForPrompt(path) }))
              .join('\n'),
          )
        : undefined,

      reason,

      critical ? t('dialog.criticalWarning') : undefined,

      request.warning,

      t('dialog.closeNotRefusal'),
    ]
      .filter(Boolean)
      .join('\n');

    const dialog = Promise.resolve(
      vscode.window.showWarningMessage(
        t('dialog.title', { action: shownAction }),
        {
          modal: true,
          detail,
        },
        ...choices,
      ),
    ).then(async (choice) => {
      if (choice === buttons.deny) {
        const feedback = await vscode.window.showInputBox({
          title: t('dialog.refusedTitle'),

          prompt: t('dialog.refusedPrompt'),
        });

        return {
          choice,
          feedback: feedback?.trim() || undefined,
        };
      }

      return choice === undefined ? undefined : { choice };
    });

    let answer:
      | {
          choice: string;
          feedback?: string;
        }
      | undefined;

    if (!signal) {
      answer = await dialog;
    } else {
      let onAbort: (() => void) | undefined;

      const cancelled = new Promise<never>((_, reject) => {
        onAbort = () => reject(cancelledWhileWaiting(request));

        signal.addEventListener('abort', onAbort, { once: true });
      });

      try {
        answer = await Promise.race([dialog, cancelled]);
      } finally {
        if (onAbort) {
          signal.removeEventListener('abort', onAbort);
        }
      }
    }

    if (!answer) {
      throw new PermissionError(
        'no_decision',
        'permission_not_decided',
        `The permission dialog was closed without a decision to ${request.action}. This is not a refusal. Nothing was executed.`,
        request.resources[0]?.path,
      );
    }

    if (answer.choice === buttons.deny) {
      for (const effect of this.effectsOf(request)) {
        this.refusedEffects.set(effect, request.action);
      }

      const feedback = answer.feedback ? ` The user added: "${sanitizeForPrompt(answer.feedback, 500)}".` : '';

      throw new PermissionError(
        'user_refused',
        'user_refused',
        `The user explicitly refused permission to ${request.action}. Nothing was executed.${feedback} Do not retry it or reach the same effect another way; ask the user instead.`,
        request.resources[0]?.path,
      );
    }

    return answer;
  }
}

// A tool's claim is only used for a resource that does not exist yet.
async function isDirectoryOnDisk(fsPath: string, claimed: boolean, known?: vscode.Uri): Promise<boolean> {
  try {
    const stat = await vscode.workspace.fs.stat(known ?? parseResourceUri(fsPath) ?? vscode.Uri.file(fsPath));

    return Boolean(stat.type & vscode.FileType.Directory);
  } catch (error) {
    const code = (error as { code?: string } | null)?.code;

    if (code !== 'FileNotFound' && code !== 'ENOENT') {
      throw error;
    }

    return claimed;
  }
}

// The keys a refusal is remembered under for what an operation does to files, whichever tool asked.
function resourceEffects(operation: PermissionOperation | undefined, resources: PermissionTarget[]): string[] {
  const [first, second] = resources;

  if (!first) {
    return [];
  }

  switch (operation) {
    case 'create':
    case 'write':
      return [contentEffect(first.path)];
    case 'delete':
      return [removalEffect(first.path)];
    case 'move':
      return [removalEffect(first.path), ...(second ? [contentEffect(second.path)] : [])];
    default:
      return [];
  }
}

// What the authorization was given for. The announced access level is the tool's wording, not part of the scope.
function scopeOf(request: ResolvedPermissionRequest): string {
  return JSON.stringify([request.resources, request.protection, request.access?.required, request.access?.whyCritical]);
}

function commonStructuralWorkspace(resources: ResolvedPermissionRequest['resources']): StructuralWorkspace | undefined {
  if (resources.length === 0) {
    return undefined;
  }

  const workspaces = resources.map((resource) =>
    resource.boundary.kind === 'structuralWorkspace' ? resource.boundary.workspace : undefined,
  );

  if (workspaces.some((workspace) => workspace === undefined)) {
    return undefined;
  }

  const first = workspaces[0];

  if (!first) {
    return undefined;
  }

  return workspaces.every(
    (workspace) => workspace?.root.toString() === first.root.toString() && workspace.kind === first.kind,
  )
    ? first
    : undefined;
}

function formatDetail(detail: string): string {
  const lines = detail.split('\n');

  const shown = lines.slice(0, MAX_DETAIL_LINES).map((line) => sanitizeForPrompt(line, MAX_DETAIL_LINE_CHARS));

  return [
    ...shown,

    ...(lines.length > MAX_DETAIL_LINES
      ? [
          t('dialog.moreLines', {
            count: lines.length - MAX_DETAIL_LINES,
          }),
        ]
      : []),
  ].join('\n');
}

function cancelledWhileWaiting(request: Pick<PermissionRequest, 'action' | 'resources'>): PermissionError {
  return new PermissionError(
    'no_decision',
    'cancelled_while_waiting',
    `The request was cancelled before the user decided whether to ${request.action}. This is not a refusal. Nothing was executed.`,
    request.resources[0]?.path,
  );
}
