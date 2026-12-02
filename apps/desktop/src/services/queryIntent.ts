export interface QueryIntentResult {
  isQuestion: boolean;
  reason: 'single_word' | 'keyword_phrase' | 'question_mark' | 'interrogative_starter' | 'interrogative_content';
  suggestedAction: 'search' | 'ask';
}

const QUESTION_STARTERS = new Set([
  'who', 'what', 'where', 'when', 'why', 'how', 'which', 'whose', 'whom',
  'is', 'are', 'was', 'were', 'can', 'could', 'would', 'should', 'will',
  'do', 'does', 'did', 'have', 'has', 'had',
  'explain', 'summarize', 'describe', 'tell',
]);

export function classifyQueryIntent(query: string): QueryIntentResult {
  const trimmed = query.trim();
  if (!trimmed) {
    return { isQuestion: false, reason: 'keyword_phrase', suggestedAction: 'search' };
  }

  if (trimmed.endsWith('?')) {
    return { isQuestion: true, reason: 'question_mark', suggestedAction: 'ask' };
  }

  const words = trimmed.toLowerCase().split(/\s+/).filter(Boolean);

  if (words.length === 1) {
    return { isQuestion: false, reason: 'single_word', suggestedAction: 'search' };
  }

  if (QUESTION_STARTERS.has(words[0])) {
    return { isQuestion: true, reason: 'interrogative_starter', suggestedAction: 'ask' };
  }

  if (words.length <= 4) {
    const hasQuestionVerb = words.some((w) =>
      ['what', 'how', 'why', 'who', 'explain', 'summarize'].includes(w)
    );
    if (!hasQuestionVerb) {
      return { isQuestion: false, reason: 'keyword_phrase', suggestedAction: 'search' };
    }
  }

  return { isQuestion: true, reason: 'interrogative_content', suggestedAction: 'ask' };
}
