import React from 'react';
import { FolderSourceInfo } from '../../services/libraryApi';
import { FolderSourceCard } from './FolderSourceCard';

export interface ConnectedSourcesSectionProps {
  sources: FolderSourceInfo[];
  scopedFolder: string | null;
  onSelectFolder: (path: string) => void;
  onClearFilter: () => void;
}

export const ConnectedSourcesSection: React.FC<ConnectedSourcesSectionProps> = ({
  sources,
  scopedFolder,
  onSelectFolder,
  onClearFilter,
}) => {
  if (sources.length === 0) return null;

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
        <span style={{ fontSize: 'var(--text-xs)', fontWeight: 'var(--font-medium)', color: 'var(--color-secondary)' }}>
          Connected source folders ({sources.length})
        </span>
        {scopedFolder && (
          <button
            type="button"
            onClick={onClearFilter}
            style={{ background: 'transparent', border: 'none', color: 'var(--color-secondary)', fontSize: '11px', cursor: 'pointer' }}
          >
            Clear filter
          </button>
        )}
      </div>
      <div style={{ display: 'flex', gap: '12px', flexWrap: 'wrap' }}>
        {sources.map((src) => (
          <FolderSourceCard
            key={src.path}
            source={src}
            isSelected={scopedFolder === src.path}
            onSelect={() => onSelectFolder(src.path)}
          />
        ))}
      </div>
    </div>
  );
};
