import type { AiContext, ContextFile, ContextFilter, ContextSource } from '../context';
import { summarizeRepositoryContext } from '../context';

export function buildOllamaSystemPrompt(
  context: AiContext,
  filter: ContextFilter,
  guide: string,
  limit: number,
): string {
  const full = composeSystemPrompt(context, filter, guide);

  if (full.length <= limit) {
    return full;
  }

  const activeFile = context.editor.activeFile;

  if (!includesContextSource(filter, 'editor') || !activeFile) {
    return full;
  }

  const room = Math.max(limit - (full.length - (activeFile.content ?? '').length), 0);
  const shrunk: AiContext = {
    ...context,
    editor: {
      ...context.editor,
      activeFile: {
        ...activeFile,
        content: cut(activeFile.content ?? '', room),
      },
    },
  };

  return composeSystemPrompt(shrunk, filter, guide);
}

function composeSystemPrompt(context: AiContext, filter: ContextFilter, guide: string): string {
  const parts = [
    'You are BezotCorp AI, a coding assistant inside VS Code.',
    'Answer clearly and focus on practical code help.',
  ];

  parts.push(guide);

  if (includesContextSource(filter, 'repository') && context.repository) {
    const guidance = summarizeRepositoryContext(context.repository);

    if (guidance) {
      parts.push(guidance);
    }
  }

  if (includesContextSource(filter, 'editor') && context.editor.activeFile) {
    parts.push(formatFile('Active file', context.editor.activeFile));
  }

  return parts.join('\\n\\n');
}

function includesContextSource(filter: ContextFilter, source: ContextSource): boolean {
  return filter === 'all' || filter.includes(source);
}

function formatFile(label: string, file: ContextFile): string {
  if (file.withheld === 'protected') {
    return `${label}: ${file.path}
Language: ${file.languageId}
Content withheld: this is a protected resource. Use read_file if you need it; the user will be asked.`;
  }

  return `${label}: ${file.path}
Language: ${file.languageId}

\`\`\`${file.languageId}
${file.content}
\`\`\``;
}

function cut(text: string, maxChars: number): string {
  return text.length <= maxChars ? text : `${text.slice(0, maxChars)}\n/* cut to fit the model context */`;
}
