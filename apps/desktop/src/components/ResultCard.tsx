import React from 'react';
import { Pin, ArrowUpRight } from 'lucide-react';
import { SearchResultItem } from '../types';
import { openSourceFile } from '../services/api';
import { FileTypeBadge } from './ui/FileTypeBadge';

export interface ResultCardProps {
  item: SearchResultItem;
  selected: boolean;
  maxScore?: number;
  highlightQuery?: string;
  onSelect: () => void;
  onPreview: () => void;
  onPin?: () => void;
}

function getMatchLabel(matchType: string): string {
  if (matchType === 'vector_semantic') return 'Related match';
  if (matchType === 'lexical_fts') return 'Exact match';
  return 'Best match';
}

function getCalibratedMatchPct(item: SearchResultItem, maxScore: number): number {
  if (maxScore > 0 && item.score > 0) {
    const ratio = item.score / maxScore;
    if (item.matchType === 'hybrid_fused') return Math.min(99, Math.max(70, Math.round(ratio * 99)));
    if (item.matchType === 'lexical_fts') return Math.min(98, Math.max(55, Math.round(ratio * 96)));
    return Math.min(95, Math.max(40, Math.round(ratio * 92)));
  }
  return item.matchType === 'lexical_fts' ? 75 : 65;
}

function compactDirectory(filePath: string): string {
  const parts = filePath.split(/[\\/]/).filter(Boolean);
  if (parts.length <= 2) return filePath;
  return parts.slice(-4, -1).join('/');
}

function renderHighlightedSnippet(snippet: string, query?: string): React.ReactNode {
  if (!query || !query.trim()) return snippet;
  const terms = query
    .trim()
    .split(/\s+/)
    .map((w) => w.replace(/[^a-zA-Z0-9_-]/g, ''))
    .filter((w) => w.length >= 2);
  if (terms.length === 0) return snippet;

  const escaped = terms.map((t) => t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
  const regex = new RegExp(`(${escaped.join('|')})`, 'gi');
  const parts = snippet.split(regex);
  return parts.map((part, i) =>
    regex.test(part) ? (
      <mark
        key={i}
        style={{
          background: 'var(--color-success-subtle)',
          color: 'var(--color-success)',
          borderRadius: '4px',
          padding: '0 4px',
          fontWeight: 500,
        }}
      >
        {part}
      </mark>
    ) : (
      part
    )
  );
}

export const ResultCard: React.FC<ResultCardProps> = ({
  item,
  selected,
  maxScore = item.score,
  highlightQuery,
  onSelect,
  onPreview,
  onPin,
}) => {
  const matchPct = getCalibratedMatchPct(item, maxScore);

  return (
    <div
      role="option"
      aria-selected={selected}
      onClick={onSelect}
      style={{
        background: 'var(--color-surface)',
        border: selected ? '1px solid var(--color-hairline-highlight)' : '1px solid var(--color-hairline)',
        borderRadius: 'var(--radius-lg)',
        padding: '18px 20px',
        display: 'flex',
        flexDirection: 'column',
        gap: '8px',
        cursor: 'pointer',
        boxShadow: selected ? '0 16px 40px -12px rgba(17, 19, 23, 0.09)' : 'var(--shadow-raised)',
        transition: 'border-color var(--duration-micro), box-shadow var(--duration-micro)',
      }}
    >
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '12px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0, flex: 1 }}>
          <FileTypeBadge fileName={item.fileName} showLabel iconSize={14} />
          <span
            style={{
              fontWeight: 'var(--font-medium)',
              fontSize: 'var(--text-base)',
              color: 'var(--color-text)',
              overflow: 'hidden',
              textOverflow: 'ellipsis',
              whiteSpace: 'nowrap',
            }}
          >
            {item.fileName}
          </span>
          {item.timestampOrPage && (
            <span style={{ fontSize: '11px', padding: '2px 8px', borderRadius: 'var(--radius-full)', background: 'var(--color-panel)', color: 'var(--color-secondary)', flexShrink: 0 }}>
              {item.timestampOrPage}
            </span>
          )}
        </div>
        <div style={{ display: 'flex', gap: '6px', flexShrink: 0 }}>
          <button
            onClick={(e) => { e.stopPropagation(); onPreview(); }}
            style={{
              background: 'var(--color-panel)',
              border: 'none',
              color: 'var(--color-text)',
              fontSize: 'var(--text-xs)',
              padding: '5px 12px',
              borderRadius: 'var(--radius-full)',
              cursor: 'pointer',
              fontFamily: 'var(--font-sans)',
            }}
          >
            Preview
          </button>
          {onPin && (
            <button
              type="button"
              title="Pin snippet to memory"
              onClick={(e) => { e.stopPropagation(); onPin(); }}
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                gap: '4px',
                background: 'var(--color-panel)',
                border: 'none',
                color: 'var(--color-secondary)',
                fontSize: 'var(--text-xs)',
                padding: '5px 10px',
                borderRadius: 'var(--radius-full)',
                cursor: 'pointer',
                fontFamily: 'var(--font-sans)',
              }}
            >
              <Pin size={12} />
              Pin
            </button>
          )}
          <button
            onClick={(e) => { e.stopPropagation(); openSourceFile(item.filePath); }}
            title="Open file"
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              justifyContent: 'center',
              width: '30px',
              height: '30px',
              background: '#111317',
              border: 'none',
              color: '#FFFFFF',
              borderRadius: 'var(--radius-full)',
              cursor: 'pointer',
            }}
          >
            <ArrowUpRight size={14} />
          </button>
        </div>
      </div>

      <div style={{ fontSize: '11px', color: 'var(--color-secondary)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
        {compactDirectory(item.filePath)}
      </div>

      <p className="selectable-text" style={{ fontSize: 'var(--text-sm)', color: 'var(--color-secondary)', lineHeight: 1.55, margin: 0, wordBreak: 'break-word' }}>
        {renderHighlightedSnippet(item.snippet, highlightQuery)}
      </p>

      <div style={{ display: 'flex', gap: '8px', alignItems: 'center', fontSize: '11px', color: 'var(--color-secondary)' }}>
        <span>{getMatchLabel(item.matchType)}</span>
        <span>·</span>
        <span className="tabular" style={{ color: 'var(--color-success)', fontWeight: 500 }}>{matchPct}% match</span>
      </div>
    </div>
  );
};
