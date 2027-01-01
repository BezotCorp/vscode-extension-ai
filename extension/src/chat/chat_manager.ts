import type { ToolRound } from '../tools/tool_round';
import type { ChatRole } from './chat_role';
import type { ChatSession } from './chat_session';
import type { ChatStorage } from './chat_storage';
import { ChatSessions, type ChatStore } from './chat_store';

export class ChatManager {
  private sessions = new ChatSessions();

  constructor(private readonly storage: ChatStorage) {}

  async load(): Promise<void> {
    this.sessions = new ChatSessions(await this.storage.load());
    this.sessions.activateMostRecentNonEmpty();
  }

  getStore(): ChatStore {
    return this.sessions.snapshot();
  }

  getActiveSession(): ChatSession {
    return this.sessions.active();
  }

  async createSession(title?: string): Promise<ChatSession> {
    const session = this.sessions.createAndActivate(title);

    await this.persist();

    return session;
  }

  async setActiveSession(sessionId: string): Promise<ChatSession | undefined> {
    const session = this.sessions.activate(sessionId);

    if (session) {
      await this.persist();
    }

    return session;
  }

  async renameSession(sessionId: string, title: string): Promise<void> {
    this.sessions.rename(sessionId, title);
    await this.persist();
  }

  async archiveSession(sessionId: string): Promise<void> {
    this.sessions.archive(sessionId);
    await this.persist();
  }

  async restoreArchivedSession(sessionId: string): Promise<void> {
    this.sessions.restoreArchived(sessionId);
    await this.persist();
  }

  async trashSession(sessionId: string): Promise<void> {
    this.sessions.trash(sessionId);
    await this.persist();
  }

  async restoreTrashedSession(sessionId: string): Promise<void> {
    this.sessions.restoreTrashed(sessionId);
    await this.persist();
  }

  async trashArchivedSessions(): Promise<void> {
    this.sessions.trashArchived();
    await this.persist();
  }

  async deleteTrashedSession(sessionId: string): Promise<void> {
    this.sessions.deleteTrashed(sessionId);
    await this.persist();
  }

  async emptyTrash(): Promise<void> {
    this.sessions.emptyTrash();
    await this.persist();
  }

  async addMessageToSession(
    sessionId: string,
    role: ChatRole,
    content: string,
    toolRounds?: ToolRound[],
  ): Promise<boolean> {
    if (!this.sessions.addMessage(sessionId, role, content, toolRounds)) {
      return false;
    }

    await this.persist();
    return true;
  }

  async clearActiveSession(): Promise<void> {
    this.sessions.clearActive();
    await this.persist();
  }

  private async persist(): Promise<void> {
    await this.storage.save(this.sessions.snapshot());
  }
}
