import React from 'react';
import { SearchResultItem } from '../types';
import { ExternalLink } from './Icons';
import { openSourceFile } from '../services/api';

export interface ResultCardProps {
  item: SearchResultItem;
  selected: boolean;
  onSelect: () => void;
  onPreview: () => void;
}

function getMatchLabel(matchType: string): string {
  if (matchType === 'vector_semantic') return 'Semantic match';
  if (matchType === 'lexical_fts') return 'Exact match';
  return 'Blended match';
}

function getModalityLabel(modality: string): string {
  if (modality === 'text') return 'Document';
  return modality.charAt(0).toUpperCase() + modality.slice(1);
}

export const ResultCard: React.FC<ResultCardProps> = ({ item, selected, onSelect, onPreview }) => (
  <div
    role="option"
    aria-selected={selected}
    onClick={onSelect}
    style={{
      background: selected ? 'var(--color-panel)' : 'var(--color-surface)',
      border: selected ? '1px solid var(--color-hairline-highlight)' : '1px solid var(--color-hairline)',
      borderRadius: 'var(--radius-md)',
      padding: '16px 20px',
      display: 'flex',
      flexDirection: 'column',
      gap: '8px',
      cursor: 'pointer',
      boxShadow: selected ? 'var(--shadow-raised)' : 'inset 0 1px 0 0 rgba(255, 255, 255, 0.04)',
      transition: 'background var(--duration-micro), border-color var(--duration-micro), box-shadow var(--duration-micro)',
    }}
  >
    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0 }}>
        <span style={{ fontWeight: 'var(--font-semibold)', fontSize: 'var(--text-sm)', color: 'var(--color-text)' }}>
          {item.fileName}
        </span>
        <span
          style={{
            fontSize: '11px',
            background: 'var(--color-hairline)',
            color: 'var(--color-secondary)',
            padding: '2px 8px',
            borderRadius: 'var(--radius-full)',
            fontWeight: 'var(--font-medium)',
          }}
        >
          {getModalityLabel(item.modality)}
        </span>
        {item.timestampOrPage && (
          <span style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
            ({item.timestampOrPage})
          </span>
        )}
      </div>
      <div style={{ display: 'flex', gap: '8px' }}>
        <button
          onClick={(e) => {
            e.stopPropagation();
            onPreview();
          }}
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
          onClick={(e) => {
            e.stopPropagation();
            openSourceFile(item.filePath);
          }}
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
      </div>
    </div>
    <p style={{ fontSize: 'var(--text-sm)', color: 'var(--color-secondary)', lineHeight: 1.5, margin: 0 }}>
      {item.snippet}
    </p>
    <div style={{ display: 'flex', gap: '12px', fontSize: '11px', color: 'var(--color-muted)' }}>
      <span>{getMatchLabel(item.matchType)}</span>
      <span>•</span>
      <span className="tabular">{(item.score * 100).toFixed(0)}% relevance</span>
    </div>
  </div>
);
