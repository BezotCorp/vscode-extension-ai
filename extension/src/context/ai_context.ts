import type { EditorContext } from './editor_context';
import type { RepositoryContext } from './repository_context';

export type AiContext = {
  editor: EditorContext;
  repository?: RepositoryContext;
};
