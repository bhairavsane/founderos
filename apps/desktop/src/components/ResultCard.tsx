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

export const ResultCard: React.FC<ResultCardProps> = ({ item, selected, onSelect, onPreview }) => (
  <div
    onClick={onSelect}
    style={{
      background: selected ? '#131b2e' : 'var(--card)',
      border: selected ? '1px solid #3b82f6' : '1px solid var(--border)',
      borderRadius: '8px',
      padding: '16px 20px',
      display: 'flex',
      flexDirection: 'column',
      gap: '8px',
      cursor: 'pointer',
      boxShadow: selected ? '0 0 0 1px #3b82f6' : 'none',
      transition: 'border-color 0.1s ease',
    }}
  >
    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
        <span style={{ fontWeight: 600, fontSize: '14px', color: 'var(--text)' }}>{item.fileName}</span>
        <span style={{ fontSize: '11px', background: '#1a2238', color: '#60a5fa', padding: '2px 8px', borderRadius: '4px', textTransform: 'uppercase', fontWeight: 600 }}>
          {item.modality}
        </span>
        {item.timestampOrPage && (
          <span style={{ fontSize: '11px', color: 'var(--muted)' }}>({item.timestampOrPage})</span>
        )}
      </div>
      <div style={{ display: 'flex', gap: '8px' }}>
        <button
          onClick={(e) => { e.stopPropagation(); onPreview(); }}
          style={{ background: '#1d4ed8', border: 'none', color: '#fff', fontSize: '12px', padding: '6px 12px', borderRadius: '6px', cursor: 'pointer' }}
        >
          Preview
        </button>
        <button
          onClick={(e) => { e.stopPropagation(); openSourceFile(item.filePath); }}
          style={{ display: 'flex', alignItems: 'center', gap: '6px', background: '#1a2238', border: '1px solid var(--border)', color: 'var(--text)', fontSize: '12px', padding: '6px 12px', borderRadius: '6px', cursor: 'pointer' }}
        >
          <ExternalLink size={12} />
          Open
        </button>
      </div>
    </div>
    <p style={{ fontSize: '13px', color: '#c4cad4', lineHeight: 1.5 }}>{item.snippet}</p>
    <div style={{ display: 'flex', gap: '12px', fontSize: '11px', color: 'var(--muted)' }}>
      <span>Score: {(item.score * 100).toFixed(1)}%</span>
      <span>Match: {item.matchType.replace('_', ' ')}</span>
    </div>
  </div>
);
