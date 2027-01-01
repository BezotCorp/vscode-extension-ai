import type { ToolRound } from '../tools/tool_round';
import type { ChatRole } from './chat_role';
import {
  addMessageToChatSession,
  type ChatSession,
  clearChatSession,
  cloneChatSession,
  createChatSession,
  normalizeChatSession,
  renameChatSession,
} from './chat_session';
import { CHAT_STORE_VERSION } from './chat_storage_constants';

// The persisted form of the conversations. Transitions belong to ChatSessions.
export type ChatStore = {
  version: typeof CHAT_STORE_VERSION;
  activeSessionId: string;
  sessions: ChatSession[];
};

export function createChatStore(): ChatStore {
  const session = createChatSession();

  return {
    version: CHAT_STORE_VERSION,
    activeSessionId: session.id,
    sessions: [session],
  };
}

export function cloneChatStore(store: ChatStore): ChatStore {
  return {
    version: CHAT_STORE_VERSION,
    activeSessionId: store.activeSessionId,
    sessions: store.sessions.map(cloneChatSession),
  };
}

export function normalizeChatStore(store: ChatStore): ChatStore {
  if (!Array.isArray(store.sessions) || store.sessions.length === 0) {
    return createChatStore();
  }

  const sessions = store.sessions.map(normalizeChatSession);
  const activeSessions = sessions.filter(isActiveSession);

  if (activeSessions.length === 0) {
    const session = createChatSession();

    sessions.unshift(session);

    return {
      version: CHAT_STORE_VERSION,
      activeSessionId: session.id,
      sessions,
    };
  }

  const activeSessionExists = activeSessions.some((session) => session.id === store.activeSessionId);

  return {
    version: CHAT_STORE_VERSION,
    activeSessionId: activeSessionExists ? store.activeSessionId : activeSessions[0].id,
    sessions,
  };
}

// Owns the conversations and their transitions. One selected conversation, neither archived nor trashed, exists at
// all times, so reading never changes anything. Everything handed out is a copy.
export class ChatSessions {
  private sessions: ChatSession[];
  private activeSessionId: string;

  constructor(store: ChatStore = createChatStore()) {
    const normalized = normalizeChatStore(store);

    this.sessions = normalized.sessions;
    this.activeSessionId = normalized.activeSessionId;
  }

  snapshot(): ChatStore {
    return cloneChatStore({
      version: CHAT_STORE_VERSION,
      activeSessionId: this.activeSessionId,
      sessions: this.sessions,
    });
  }

  active(): ChatSession {
    return cloneChatSession(this.selected());
  }

  createAndActivate(title?: string): ChatSession {
    const current = this.selected();
    const empty =
      current.messages.length === 0
        ? current
        : this.sessions.find((session) => isActiveSession(session) && session.messages.length === 0);

    if (empty) {
      this.activeSessionId = empty.id;
      return cloneChatSession(empty);
    }

    const session = createChatSession(title);

    this.sessions.unshift(session);
    this.activeSessionId = session.id;

    return cloneChatSession(session);
  }

  activateMostRecentNonEmpty(): ChatSession {
    if (this.selected().messages.length === 0) {
      const mostRecent = this.sessions
        .filter((session) => isActiveSession(session) && session.messages.length > 0)
        .sort((left, right) => right.updatedAt.localeCompare(left.updatedAt))[0];

      if (mostRecent) {
        this.activeSessionId = mostRecent.id;
      }
    }

    return this.active();
  }

  activate(sessionId: string): ChatSession | undefined {
    const session = this.find(sessionId, isActiveSession);

    if (!session) {
      return undefined;
    }

    this.activeSessionId = session.id;

    return cloneChatSession(session);
  }

  addMessage(sessionId: string, role: ChatRole, content: string, toolRounds?: ToolRound[]): boolean {
    const session = this.find(sessionId);

    if (!session) {
      return false;
    }

    addMessageToChatSession(session, role, content, toolRounds);

    return true;
  }

  rename(sessionId: string, title: string): void {
    const session = this.find(sessionId, isActiveSession);

    if (session) {
      renameChatSession(session, title);
    }
  }

  archive(sessionId: string): void {
    const session = this.find(sessionId, isActiveSession);

    if (!session) {
      return;
    }

    session.archivedAt = new Date().toISOString();
    session.updatedAt = session.archivedAt;
    this.ensureSelection();
  }

  restoreArchived(sessionId: string): void {
    const session = this.find(
      sessionId,
      (candidate) => candidate.archivedAt !== undefined && candidate.trashedAt === undefined,
    );

    if (session) {
      session.archivedAt = undefined;
      session.updatedAt = new Date().toISOString();
    }
  }

  trash(sessionId: string): void {
    const session = this.find(sessionId, (candidate) => candidate.trashedAt === undefined);

    if (!session) {
      return;
    }

    const now = new Date().toISOString();

    session.trashedAt = now;
    session.updatedAt = now;
    this.ensureSelection();
  }

  restoreTrashed(sessionId: string): void {
    const session = this.find(sessionId, (candidate) => candidate.trashedAt !== undefined);

    if (session) {
      session.trashedAt = undefined;
      session.updatedAt = new Date().toISOString();
    }
  }

  trashArchived(): void {
    const now = new Date().toISOString();

    for (const session of this.sessions) {
      if (session.archivedAt !== undefined && session.trashedAt === undefined) {
        session.trashedAt = now;
        session.updatedAt = now;
      }
    }
  }

  deleteTrashed(sessionId: string): void {
    const session = this.find(sessionId, (candidate) => candidate.trashedAt !== undefined);

    if (session) {
      this.sessions = this.sessions.filter((candidate) => candidate !== session);
      this.ensureSelection();
    }
  }

  emptyTrash(): void {
    this.sessions = this.sessions.filter((session) => session.trashedAt === undefined);
    this.ensureSelection();
  }

  clearActive(): void {
    clearChatSession(this.selected());
  }

  private find(sessionId: string, accepts: (session: ChatSession) => boolean = () => true): ChatSession | undefined {
    return this.sessions.find((session) => session.id === sessionId && accepts(session));
  }

  private selected(): ChatSession {
    const session = this.find(this.activeSessionId, isActiveSession);

    if (!session) {
      throw new Error('No conversation is selected.');
    }

    return session;
  }

  // Restores the invariant after a transition that may have removed the selected conversation.
  private ensureSelection(): void {
    if (this.find(this.activeSessionId, isActiveSession)) {
      return;
    }

    let session = this.sessions.find(isActiveSession);

    if (!session) {
      session = createChatSession();
      this.sessions.unshift(session);
    }

    this.activeSessionId = session.id;
  }
}

function isActiveSession(session: ChatSession): boolean {
  return session.archivedAt === undefined && session.trashedAt === undefined;
}
