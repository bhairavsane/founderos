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
    <div style={{ display: 'flex', flexWrap: 'wrap', gap: '8px', marginTop: '16px', marginBottom: '22px' }}>
      {MODALITY_OPTIONS.map((opt) => {
        const isActive = activeModality === opt.id;
        return (
          <button
            key={opt.id}
            onClick={() => onChange(opt.id)}
            style={{
              padding: '7px 16px',
              borderRadius: 'var(--radius-full)',
              border: isActive ? '1px solid #111317' : '1px solid var(--color-hairline)',
              background: isActive ? '#111317' : 'var(--color-surface)',
              color: isActive ? '#FFFFFF' : 'var(--color-secondary)',
              fontSize: 'var(--text-xs)',
              fontWeight: isActive ? 500 : 400,
              cursor: 'pointer',
              boxShadow: isActive ? '0 4px 12px rgba(17, 19, 23, 0.1)' : '0 2px 6px rgba(17, 19, 23, 0.02)',
              transition: 'background var(--duration-micro), color var(--duration-micro)',
            }}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
};
