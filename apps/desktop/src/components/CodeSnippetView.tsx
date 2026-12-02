import React, { useEffect, useRef } from 'react';
import { BoundedPreviewLine } from '../types.ts';

interface CodeSnippetViewProps {
  lines: BoundedPreviewLine[];
  query?: string;
  matchLine?: number | null;
  truncated?: boolean;
  startLine?: number;
  totalLines?: number;
}

const TOKEN_RE =
  /(\/\/.*$|#.*$|--.*$|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`[^`]*`|\b(?:const|let|var|fn|pub|async|await|return|import|from|export|if|else|match|struct|impl|enum|interface|type|function|def|class|try|catch|for|while|use|mod)\b|\b\d+(?:\.\d+)?\b)/;

const KEYWORD_SET = new Set([
  'const', 'let', 'var', 'fn', 'pub', 'async', 'await', 'return', 'import', 'from',
  'export', 'if', 'else', 'match', 'struct', 'impl', 'enum', 'interface', 'type',
  'function', 'def', 'class', 'try', 'catch', 'for', 'while', 'use', 'mod',
]);

function highlightTermMatches(chunk: string, terms: string[], keyBase: string): React.ReactNode {
  if (terms.length === 0 || !chunk) return chunk;
  const escaped = terms.map((t) => t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
  const re = new RegExp(`(${escaped.join('|')})`, 'gi');
  const parts = chunk.split(re);
  if (parts.length <= 1) return chunk;
  return parts.map((part, idx) =>
    terms.some((t) => part.toLowerCase() === t) ? (
      <mark
        key={`${keyBase}-m-${idx}`}
        style={{ background: 'rgba(250, 204, 21, 0.3)', color: '#fef08a', borderRadius: '2px', padding: '0 1px' }}
      >
        {part}
      </mark>
    ) : (
      part
    )
  );
}

function renderSyntaxLine(text: string, terms: string[], lineNumber: number): React.ReactNode {
  if (!text) return ' ';
  const segments = text.split(TOKEN_RE);
  return segments.map((seg, idx) => {
    if (!seg) return null;
    const key = `${lineNumber}-${idx}`;
    let color = '#e2e8f0';
    if (seg.startsWith('//') || seg.startsWith('#') || seg.startsWith('--')) color = '#64748b';
    else if (seg.startsWith('"') || seg.startsWith("'") || seg.startsWith('`')) color = '#86efac';
    else if (KEYWORD_SET.has(seg)) color = '#c084fc';
    else if (/^\d/.test(seg)) color = '#fbbf24';
    return (
      <span key={key} style={{ color }}>
        {highlightTermMatches(seg, terms, key)}
      </span>
    );
  });
}

export const CodeSnippetView: React.FC<CodeSnippetViewProps> = ({
  lines,
  query = '',
  matchLine,
  truncated = false,
  startLine = 1,
  totalLines = 0,
}) => {
  const matchRef = useRef<HTMLDivElement | null>(null);
  const queryTerms = query
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .filter((t) => t.length >= 2);

  useEffect(() => {
    matchRef.current?.scrollIntoView?.({ block: 'center' });
  }, [matchLine, lines]);

  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        border: '1px solid #1e293b',
        borderRadius: '8px',
        background: '#060911',
        overflow: 'hidden',
      }}
    >
      <div
        style={{
          display: 'flex',
          justifyContent: 'space-between',
          padding: '6px 10px',
          fontSize: '10px',
          color: '#94a3b8',
          borderBottom: '1px solid #1e293b',
          background: 'rgba(15, 23, 42, 0.7)',
        }}
      >
        <span>
          {totalLines > 0
            ? `Lines ${startLine}–${startLine + Math.max(0, lines.length - 1)} of ${totalLines}`
            : 'Code preview'}
        </span>
        {truncated && <span>Bounded ≤32 KB window</span>}
      </div>
      <div
        style={{
          maxHeight: '260px',
          overflowY: 'auto',
          padding: '8px 0',
          fontFamily: 'var(--font-mono, ui-monospace, SFMono-Regular, Menlo, monospace)',
          fontSize: '11.5px',
          lineHeight: 1.55,
        }}
      >
        {lines.map((line) => {
          const isMatch = line.isMatch || line.lineNumber === matchLine;
          return (
            <div
              key={line.lineNumber}
              ref={isMatch ? matchRef : undefined}
              data-match={isMatch ? 'true' : undefined}
              style={{
                display: 'flex',
                padding: '1px 10px',
                background: isMatch ? 'rgba(59, 130, 246, 0.2)' : 'transparent',
                borderLeft: isMatch ? '2px solid #60a5fa' : '2px solid transparent',
              }}
            >
              <span
                style={{
                  width: '38px',
                  flexShrink: 0,
                  userSelect: 'none',
                  textAlign: 'right',
                  paddingRight: '10px',
                  color: isMatch ? '#93c5fd' : '#475569',
                }}
              >
                {line.lineNumber}
              </span>
              <span style={{ whiteSpace: 'pre-wrap', wordBreak: 'break-word', flex: 1 }}>
                {renderSyntaxLine(line.text, queryTerms, line.lineNumber)}
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
};
