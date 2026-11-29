import React from 'react';
import { Pin } from 'lucide-react';
import { SearchResultItem } from '../types';
import { ExternalLink } from './Icons';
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
  if (matchType === 'vector_semantic') return 'Semantic match';
  if (matchType === 'lexical_fts') return 'Exact match';
  return 'Hybrid best match';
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
  const parent = parts.slice(-4, -1);
  return parent.join('/');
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
          background: 'var(--color-accent-subtle)',
          color: 'var(--color-accent-highlight)',
          borderRadius: '3px',
          padding: '0 2px',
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
        background: selected ? 'var(--color-panel)' : 'var(--color-surface)',
        border: selected ? '1px solid var(--color-hairline-highlight)' : '1px solid var(--color-hairline)',
        borderRadius: 'var(--radius-md)',
        padding: '14px 18px',
        display: 'flex',
        flexDirection: 'column',
        gap: '8px',
        cursor: 'pointer',
        boxShadow: selected ? 'var(--shadow-raised)' : 'inset 0 1px 0 0 rgba(255, 255, 255, 0.04)',
        transition: 'background var(--duration-micro), border-color var(--duration-micro), box-shadow var(--duration-micro)',
      }}
    >
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '12px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0, flex: 1 }}>
          <FileTypeBadge fileName={item.fileName} showLabel iconSize={14} />
          <span
            style={{
              fontWeight: 'var(--font-semibold)',
              fontSize: 'var(--text-sm)',
              color: 'var(--color-text)',
              overflow: 'hidden',
              textOverflow: 'ellipsis',
              whiteSpace: 'nowrap',
            }}
          >
            {item.fileName}
          </span>
          {item.timestampOrPage && (
            <span style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', flexShrink: 0 }}>
              ({item.timestampOrPage})
            </span>
          )}
        </div>
        <div style={{ display: 'flex', gap: '8px', flexShrink: 0 }}>
          <button
            onClick={(e) => { e.stopPropagation(); onPreview(); }}
            style={{
              background: 'var(--color-surface-hover)',
              border: '1px solid var(--color-hairline)',
              color: 'var(--color-text)',
              fontSize: 'var(--text-xs)',
              padding: '4px 10px',
              borderRadius: 'var(--radius-sm)',
              cursor: 'pointer',
              fontFamily: 'var(--font-sans)',
            }}
          >
            Preview
          </button>
          <button
            onClick={(e) => { e.stopPropagation(); openSourceFile(item.filePath); }}
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: '4px',
              background: 'transparent',
              border: '1px solid var(--color-hairline)',
              color: 'var(--color-secondary)',
              fontSize: 'var(--text-xs)',
              padding: '4px 10px',
              borderRadius: 'var(--radius-sm)',
              cursor: 'pointer',
              fontFamily: 'var(--font-sans)',
            }}
          >
            <ExternalLink size={12} />
            Open
          </button>
          {onPin && (
            <button
              type="button"
              title="Pin snippet to memory"
              onClick={(e) => { e.stopPropagation(); onPin(); }}
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: '4px',
                background: 'transparent',
                border: '1px solid var(--color-hairline)',
                color: 'var(--color-secondary)',
                fontSize: 'var(--text-xs)',
                padding: '4px 8px',
                borderRadius: 'var(--radius-sm)',
                cursor: 'pointer',
                fontFamily: 'var(--font-sans)',
              }}
            >
              <Pin size={12} />
              Pin
            </button>
          )}
        </div>
      </div>

      <div style={{ fontSize: '11px', fontFamily: 'var(--font-mono)', color: '#94a3b8', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
        {compactDirectory(item.filePath)}
      </div>

      <p className="selectable-text" style={{ fontSize: 'var(--text-sm)', color: 'var(--color-secondary)', lineHeight: 1.55, margin: 0, wordBreak: 'break-word' }}>
        {renderHighlightedSnippet(item.snippet, highlightQuery)}
      </p>

      <div style={{ display: 'flex', gap: '10px', alignItems: 'center', fontSize: '11px', color: 'var(--color-secondary)' }}>
        <span>{getMatchLabel(item.matchType)}</span>
        <span style={{ color: 'var(--color-muted)' }}>·</span>
        <span className="tabular" style={{ color: 'var(--color-success)' }}>{matchPct}% match</span>
      </div>
    </div>
  );
};
