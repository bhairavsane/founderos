import React from 'react';
import { Modality } from '../../types';

export const MODALITY_OPTIONS: { id: Modality | 'all'; label: string }[] = [
  { id: 'all', label: 'All' },
  { id: 'text', label: 'Documents' },
  { id: 'image', label: 'Images' },
  { id: 'audio', label: 'Audio' },
  { id: 'video', label: 'Video' },
];

interface SearchModalityTabsProps {
  activeModality: Modality | 'all';
  onChange: (mod: Modality | 'all') => void;
}

export const SearchModalityTabs: React.FC<SearchModalityTabsProps> = ({
  activeModality,
  onChange,
}) => {
  return (
    <div style={{ display: 'flex', gap: '8px', marginTop: '16px', marginBottom: '24px' }}>
      {MODALITY_OPTIONS.map((opt) => {
        const isActive = activeModality === opt.id;
        return (
          <button
            key={opt.id}
            onClick={() => onChange(opt.id)}
            style={{
              padding: '6px 14px',
              borderRadius: 'var(--radius-full)',
              border: 'none',
              background: isActive ? 'var(--color-panel)' : 'transparent',
              color: isActive ? 'var(--color-text)' : 'var(--color-secondary)',
              fontSize: 'var(--text-xs)',
              fontWeight: isActive ? 600 : 400,
              cursor: 'pointer',
              boxShadow: isActive ? 'var(--shadow-raised)' : 'none',
            }}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
};
