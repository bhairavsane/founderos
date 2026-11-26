import React from 'react';
import { SourceChunk } from '../types.ts';
import { parseGroundedText } from '../services/citationParser.ts';

function renderInlineStyle(text: string, keyPrefix: string): React.ReactNode {
  const parts = text.split(/(\*\*[^*]+\*\*|`[^`]+`)/g);
  return parts.map((part, idx) => {
    if (part.startsWith('**') && part.endsWith('**') && part.length > 4) {
      return (
        <strong key={`${keyPrefix}-${idx}`} style={{ fontWeight: 'var(--font-semibold)', color: 'var(--color-text)' }}>
          {part.slice(2, -2)}
        </strong>
      );
    }
    if (part.startsWith('`') && part.endsWith('`') && part.length > 2) {
      return (
        <code
          key={`${keyPrefix}-${idx}`}
          style={{
            fontFamily: 'var(--font-mono)',
            fontSize: '0.9em',
            background: 'var(--color-panel)',
            border: '1px solid var(--color-hairline)',
            borderRadius: '4px',
            padding: '1px 5px',
            color: 'var(--color-text)',
          }}
        >
          {part.slice(1, -1)}
        </code>
      );
    }
    return part;
  });
}

function renderSegmentedLine(
  line: string,
  sources: SourceChunk[],
  onOpenSource: (filePath: string) => void,
  onHoverChunk: (chunk: SourceChunk | null) => void,
  lineIdx: number
): React.ReactNode {
  const segments = parseGroundedText(line, sources);
  return segments.map((seg, idx) => {
    if (seg.type === 'text') {
      return <span key={`${lineIdx}-${idx}`}>{renderInlineStyle(seg.content, `${lineIdx}-${idx}`)}</span>;
    }
    return (
      <button
        key={`${lineIdx}-${idx}`}
        onClick={() => onOpenSource(seg.chunk.filePath)}
        onMouseEnter={() => onHoverChunk(seg.chunk)}
        onMouseLeave={() => onHoverChunk(null)}
        style={{
          display: 'inline-flex',
          alignItems: 'center',
          margin: '0 3px',
          padding: '1px 6px',
          borderRadius: 'var(--radius-sm)',
          background: 'var(--color-surface)',
          color: 'var(--color-accent-highlight)',
          border: '1px solid var(--color-hairline-highlight)',
          fontSize: '11px',
          fontWeight: 600,
          cursor: 'pointer',
          fontFamily: 'var(--font-mono)',
        }}
        title={`${seg.chunk.displayName}: ${seg.chunk.excerpt}`}
      >
        [{seg.sourceIndex}]
      </button>
    );
  });
}

interface MarkdownContentProps {
  text: string;
  sources: SourceChunk[];
  onOpenSource: (filePath: string) => void;
  onHoverChunk: (chunk: SourceChunk | null) => void;
}

export const MarkdownContent: React.FC<MarkdownContentProps> = ({
  text,
  sources,
  onOpenSource,
  onHoverChunk,
}) => {
  if (!text) return null;
  const lines = text.split('\n');

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
      {lines.map((rawLine, idx) => {
        const line = rawLine.trimEnd();
        const trimmed = line.trim();
        if (!trimmed) {
          return <div key={idx} style={{ height: '4px' }} />;
        }
        const headingMatch = trimmed.match(/^(#{1,3})\s+(.+)$/);
        if (headingMatch) {
          const level = headingMatch[1].length;
          return (
            <div key={idx} style={{ fontSize: level === 1 ? '17px' : '15px', fontWeight: 600, color: 'var(--color-text)', marginTop: '4px' }}>
              {renderSegmentedLine(headingMatch[2], sources, onOpenSource, onHoverChunk, idx)}
            </div>
          );
        }
        const bulletMatch = trimmed.match(/^[-*•]\s+(.+)$/);
        if (bulletMatch) {
          return (
            <div key={idx} style={{ display: 'flex', gap: '8px', paddingLeft: '4px' }}>
              <span style={{ color: 'var(--color-accent)', flexShrink: 0 }}>•</span>
              <span style={{ flex: 1 }}>
                {renderSegmentedLine(bulletMatch[1], sources, onOpenSource, onHoverChunk, idx)}
              </span>
            </div>
          );
        }
        const numMatch = trimmed.match(/^(\d+\.)\s+(.+)$/);
        if (numMatch) {
          return (
            <div key={idx} style={{ display: 'flex', gap: '8px', paddingLeft: '4px' }}>
              <span style={{ color: 'var(--color-secondary)', fontWeight: 600, flexShrink: 0 }}>{numMatch[1]}</span>
              <span style={{ flex: 1 }}>
                {renderSegmentedLine(numMatch[2], sources, onOpenSource, onHoverChunk, idx)}
              </span>
            </div>
          );
        }
        return (
          <div key={idx}>
            {renderSegmentedLine(trimmed, sources, onOpenSource, onHoverChunk, idx)}
          </div>
        );
      })}
    </div>
  );
};
