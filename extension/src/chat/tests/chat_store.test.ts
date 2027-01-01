import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../i18n', () => ({
  defaultChatTitle: () => 'New conversation',
  isDefaultChatTitle: (title: string) => ['New chat', 'New conversation', 'Nouvelle conversation'].includes(title),
}));

import { CHAT_STORE_VERSION } from '../chat_storage_constants';
import { ChatSessions, type ChatStore, cloneChatStore, createChatStore, normalizeChatStore } from '../chat_store';

type Session = ChatStore['sessions'][number];

const at = '2026-11-06T09:00:00.000Z';

function session(id: string, extra: Partial<Session> = {}): Session {
  return { id, title: id, createdAt: at, updatedAt: at, messages: [], ...extra };
}

function addUserMessage(target: Session, content = 'Hello', createdAt = '2026-11-06T10:00:00.000Z'): void {
  target.messages.push({ role: 'user', content, createdAt });
  target.updatedAt = createdAt;
}

const message = { role: 'user' as const, content: 'Hello', createdAt: at };

function sessionsOf(...items: Session[]): ChatSessions {
  return new ChatSessions({ version: CHAT_STORE_VERSION, activeSessionId: items[0]?.id ?? '', sessions: items });
}

const find = (sessions: ChatSessions, id: string) => sessions.snapshot().sessions.find((item) => item.id === id);
const activeId = (sessions: ChatSessions) => sessions.snapshot().activeSessionId;

describe('chat_store', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date('2026-11-06T10:00:00.000Z'));
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  describe('createChatStore', () => {
    it('creates a store with one active empty session', () => {
      const store = createChatStore();

      expect(store.version).toBe(CHAT_STORE_VERSION);
      expect(store.sessions).toHaveLength(1);
      expect(store.activeSessionId).toBe(store.sessions[0]?.id);
      expect(store.sessions[0]?.messages).toEqual([]);
      expect(store.sessions[0]?.archivedAt).toBeUndefined();
      expect(store.sessions[0]?.trashedAt).toBeUndefined();
    });
  });

  describe('cloneChatStore', () => {
    it('creates a distinct copy of the store, sessions and messages', () => {
      const store = createChatStore();

      addUserMessage(store.sessions[0]);

      const clone = cloneChatStore(store);

      expect(clone).toEqual(store);
      expect(clone).not.toBe(store);
      expect(clone.sessions).not.toBe(store.sessions);
      expect(clone.sessions[0]).not.toBe(store.sessions[0]);
      expect(clone.sessions[0]?.messages).not.toBe(store.sessions[0]?.messages);
      expect(clone.sessions[0]?.messages[0]).not.toBe(store.sessions[0]?.messages[0]);
    });

    it('does not mutate the original when the cloned session is modified', () => {
      const store = createChatStore();
      const clone = cloneChatStore(store);

      clone.sessions[0].title = 'Modified title';

      expect(store.sessions[0].title).toBe('New conversation');
    });
  });

  describe('normalizeChatStore', () => {
    it('normalizes a non-string session title', () => {
      const corruptedStore = {
        version: CHAT_STORE_VERSION,
        activeSessionId: 'session-id',
        sessions: [
          {
            id: 'session-id',
            title: 123,
            createdAt: '2026-11-06T10:00:00.000Z',
            updatedAt: '2026-11-06T10:00:00.000Z',
            messages: [],
          },
        ],
      };

      const normalized = normalizeChatStore(corruptedStore as unknown as ChatStore);

      expect(normalized.sessions[0]?.title).toBe('New conversation');
    });

    it('creates a new session when the store has no sessions', () => {
      const store = {
        version: CHAT_STORE_VERSION,
        activeSessionId: 'missing',
        sessions: [],
      } satisfies ChatStore;

      const normalized = normalizeChatStore(store);

      expect(normalized.sessions).toHaveLength(1);
      expect(normalized.activeSessionId).toBe(normalized.sessions[0]?.id);
    });

    it('creates a new session when sessions is not an array', () => {
      const corruptedStore = {
        version: CHAT_STORE_VERSION,
        activeSessionId: 'missing',
        sessions: 'definitely-not-sessions',
      };

      const normalized = normalizeChatStore(corruptedStore as unknown as ChatStore);

      expect(normalized.sessions).toHaveLength(1);
      expect(normalized.activeSessionId).toBe(normalized.sessions[0]?.id);
    });

    it('preserves a valid active session id', () => {
      const store = createChatStore();
      const originalId = store.activeSessionId;

      const normalized = normalizeChatStore(store);

      expect(normalized.activeSessionId).toBe(originalId);
    });

    it('selects the first active session when activeSessionId is invalid', () => {
      const store = createChatStore();

      addUserMessage(store.sessions[0]);

      store.sessions.unshift(session('second'));
      store.activeSessionId = 'missing';

      const normalized = normalizeChatStore(store);

      expect(normalized.activeSessionId).toBe('second');
    });

    it('creates an active session when every existing session is archived', () => {
      const store = createChatStore();
      const archivedId = store.sessions[0].id;

      store.sessions[0].archivedAt = '2026-11-06T09:00:00.000Z';

      const normalized = normalizeChatStore(store);

      expect(normalized.sessions).toHaveLength(2);
      expect(normalized.activeSessionId).not.toBe(archivedId);

      const active = normalized.sessions.find((session) => session.id === normalized.activeSessionId);

      expect(active?.archivedAt).toBeUndefined();
      expect(active?.trashedAt).toBeUndefined();
    });

    it('creates an active session when every existing session is trashed', () => {
      const store = createChatStore();
      const trashedId = store.sessions[0].id;

      store.sessions[0].trashedAt = '2026-11-06T09:00:00.000Z';

      const normalized = normalizeChatStore(store);

      expect(normalized.sessions).toHaveLength(2);
      expect(normalized.activeSessionId).not.toBe(trashedId);
    });
  });

  describe('ChatSessions', () => {
    it('hands out copies', () => {
      const sessions = sessionsOf(session('a'));

      sessions.active().messages.push(message);
      sessions.snapshot().sessions.length = 0;

      expect(sessions.snapshot().sessions).toHaveLength(1);
      expect(sessions.active().messages).toEqual([]);
    });

    it('does not keep a reference to the store it was built from', () => {
      const store = createChatStore();
      const sessions = new ChatSessions(store);

      store.sessions.length = 0;

      expect(sessions.snapshot().sessions).toHaveLength(1);
    });

    it('selects a conversation when built from a selection that is not usable', () => {
      const sessions = sessionsOf(session('archived', { archivedAt: at }), session('open'));

      expect(activeId(sessions)).toBe('open');
    });

    it('reuses the selected empty conversation, or another empty one', () => {
      const selected = sessionsOf(session('empty'));

      expect(selected.createAndActivate().id).toBe('empty');

      const other = sessionsOf(session('full', { messages: [message] }), session('empty'));

      expect(other.createAndActivate().id).toBe('empty');
      expect(activeId(other)).toBe('empty');
      expect(other.snapshot().sessions).toHaveLength(2);
    });

    it('creates a conversation in first place when none is empty', () => {
      const sessions = sessionsOf(session('full', { messages: [message] }));
      const created = sessions.createAndActivate();

      expect(created.messages).toEqual([]);
      expect(sessions.snapshot().sessions[0]?.id).toBe(created.id);
      expect(activeId(sessions)).toBe(created.id);
    });

    it('activates the most recently updated non-empty conversation only when the selected one is empty', () => {
      const full = session('full', { messages: [message], updatedAt: '2026-11-06T08:00:00.000Z' });
      const newer = session('newer', { messages: [message], updatedAt: '2026-11-06T09:30:00.000Z' });

      expect(sessionsOf(full, newer).activateMostRecentNonEmpty().id).toBe('full');
      expect(sessionsOf(session('empty'), full, newer).activateMostRecentNonEmpty().id).toBe('newer');
      expect(sessionsOf(session('empty')).activateMostRecentNonEmpty().id).toBe('empty');
    });

    it('activates only a conversation that is neither archived nor trashed', () => {
      const sessions = sessionsOf(
        session('a'),
        session('b'),
        session('archived', { archivedAt: at }),
        session('trashed', { trashedAt: at }),
      );

      expect(sessions.activate('b')?.id).toBe('b');
      expect(sessions.activate('archived')).toBeUndefined();
      expect(sessions.activate('trashed')).toBeUndefined();
      expect(sessions.activate('missing')).toBeUndefined();
      expect(activeId(sessions)).toBe('b');
    });

    it('renames only a conversation that is neither archived nor trashed', () => {
      const sessions = sessionsOf(session('a'), session('archived', { archivedAt: at }));

      sessions.rename('a', '  Renamed  ');
      sessions.rename('archived', 'Renamed');
      sessions.rename('missing', 'Renamed');

      expect(find(sessions, 'a')?.title).toBe('Renamed');
      expect(find(sessions, 'archived')?.title).toBe('archived');
    });

    it('archives with a new date and moves the selection away', () => {
      const sessions = sessionsOf(session('a'), session('b'));

      vi.setSystemTime(new Date('2026-11-06T11:00:00.000Z'));
      sessions.archive('a');
      sessions.archive('missing');

      expect(find(sessions, 'a')).toMatchObject({
        archivedAt: '2026-11-06T11:00:00.000Z',
        updatedAt: '2026-11-06T11:00:00.000Z',
      });
      expect(activeId(sessions)).toBe('b');
    });

    it('creates a replacement when the last conversation is archived or trashed', () => {
      for (const leave of ['archive', 'trash'] as const) {
        const sessions = sessionsOf(session('only'));

        sessions[leave]('only');

        expect(sessions.snapshot().sessions).toHaveLength(2);
        expect(sessions.active().id).not.toBe('only');
      }
    });

    it('restores an archived conversation unless it is also trashed', () => {
      const sessions = sessionsOf(
        session('open'),
        session('archived', { archivedAt: at }),
        session('both', { archivedAt: at, trashedAt: at }),
      );

      vi.setSystemTime(new Date('2026-11-06T11:00:00.000Z'));
      sessions.restoreArchived('archived');
      sessions.restoreArchived('both');
      sessions.restoreArchived('open');

      expect(find(sessions, 'archived')?.archivedAt).toBeUndefined();
      expect(find(sessions, 'archived')?.updatedAt).toBe('2026-11-06T11:00:00.000Z');
      expect(find(sessions, 'both')?.archivedAt).toBe(at);
      expect(find(sessions, 'open')?.updatedAt).toBe(at);
    });

    it('trashes once, and restores only what is trashed', () => {
      const sessions = sessionsOf(session('open'), session('gone', { trashedAt: at }));

      vi.setSystemTime(new Date('2026-11-06T11:00:00.000Z'));
      sessions.trash('gone');

      expect(find(sessions, 'gone')?.trashedAt).toBe(at);

      sessions.restoreTrashed('open');

      expect(find(sessions, 'open')?.updatedAt).toBe(at);

      sessions.restoreTrashed('gone');

      expect(find(sessions, 'gone')?.trashedAt).toBeUndefined();
      expect(find(sessions, 'gone')?.updatedAt).toBe('2026-11-06T11:00:00.000Z');
    });

    it('trashes every archived conversation that is not already trashed', () => {
      const sessions = sessionsOf(
        session('open'),
        session('archived', { archivedAt: at }),
        session('trashed', { archivedAt: at, trashedAt: at }),
      );

      vi.setSystemTime(new Date('2026-11-06T11:00:00.000Z'));
      sessions.trashArchived();

      expect(find(sessions, 'archived')?.trashedAt).toBe('2026-11-06T11:00:00.000Z');
      expect(find(sessions, 'trashed')?.trashedAt).toBe(at);
      expect(find(sessions, 'open')?.trashedAt).toBeUndefined();
    });

    it('permanently deletes only trashed conversations', () => {
      const sessions = sessionsOf(session('open'), session('a', { trashedAt: at }), session('b', { trashedAt: at }));

      sessions.deleteTrashed('open');
      sessions.deleteTrashed('a');

      expect(sessions.snapshot().sessions.map((item) => item.id)).toEqual(['open', 'b']);

      sessions.emptyTrash();

      expect(sessions.snapshot().sessions.map((item) => item.id)).toEqual(['open']);
    });

    it('adds a message to a known conversation only', () => {
      const sessions = sessionsOf(session('a'));

      expect(sessions.addMessage('a', 'user', 'hello')).toBe(true);
      expect(sessions.addMessage('missing', 'user', 'hello')).toBe(false);
      expect(sessions.active().messages).toHaveLength(1);
    });

    it('clears the selected conversation and resets its title', () => {
      const sessions = sessionsOf(session('a', { title: 'Custom', messages: [message] }));

      vi.setSystemTime(new Date('2026-11-06T11:00:00.000Z'));
      sessions.clearActive();

      expect(sessions.active()).toMatchObject({
        title: 'New conversation',
        messages: [],
        updatedAt: '2026-11-06T11:00:00.000Z',
      });
    });
  });
});
