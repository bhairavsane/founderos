import type { SourceChunk } from '../types.ts';

export type TextSegment =
  | { type: 'text'; content: string }
  | { type: 'citation'; sourceIndex: number; chunk: SourceChunk };

export class SplitTokenBuffer {
  private buffer = '';

  public processToken(token: string): string {
    this.buffer += token;

    // Check if buffer contains an open unclosed bracket
    const lastOpen = this.buffer.lastIndexOf('[');
    const lastClose = this.buffer.lastIndexOf(']');

    if (lastOpen !== -1 && (lastClose === -1 || lastClose < lastOpen)) {
      // If the unclosed bracket is longer than 20 chars, it's not a citation tag
      if (this.buffer.length - lastOpen > 20) {
        const out = this.buffer;
        this.buffer = '';
        return out;
      }
      // Hold everything from lastOpen in the buffer
      const ready = this.buffer.slice(0, lastOpen);
      this.buffer = this.buffer.slice(lastOpen);
      return ready;
    }

    const out = this.buffer;
    this.buffer = '';
    return out;
  }

  public flush(): string {
    const out = this.buffer;
    this.buffer = '';
    return out;
  }
}

export function parseGroundedText(text: string, sources: SourceChunk[]): TextSegment[] {
  if (!text) return [];
  const segments: TextSegment[] = [];
  const regex = /\[(\d+(?:\s*,\s*\d+)*)\]/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;

  while ((match = regex.exec(text)) !== null) {
    if (match.index > lastIndex) {
      segments.push({
        type: 'text',
        content: text.slice(lastIndex, match.index),
      });
    }

    const rawNums = match[1].split(',').map((s) => parseInt(s.trim(), 10));
    const allValid =
      sources.length > 0 &&
      rawNums.every((n) => !isNaN(n) && n >= 1 && n <= sources.length);

    if (allValid) {
      for (const n of rawNums) {
        segments.push({
          type: 'citation',
          sourceIndex: n,
          chunk: sources[n - 1],
        });
      }
    } else {
      segments.push({
        type: 'text',
        content: match[0],
      });
    }

    lastIndex = regex.lastIndex;
  }

  if (lastIndex < text.length) {
    segments.push({
      type: 'text',
      content: text.slice(lastIndex),
    });
  }

  return segments;
}

export function isRefusalResponse(text: string): boolean {
  const low = text.trim().toLowerCase();
  if (!low) return false;
  return (
    low.includes('i could not find') ||
    low.includes('could not find enough detail') ||
    low.includes('do not contain enough detail') ||
    low.includes('no grounded evidence found') ||
    low.includes('no relevant records found') ||
    low.includes('do not mention any') ||
    low.includes('cannot answer from the provided') ||
    (low.startsWith('i found ') && low.includes('no text to answer from'))
  );
}

export function stripOrphanCitations(text: string): string {
  return text.replace(/\s*\[(?:\d+(?:\s*,\s*\d+)*)\]/g, '');
}
