import React from 'react';
import { SearchResultItem } from '../../types';
import { ResultCard } from '../ResultCard';

interface SearchResultListProps {
  primaryResults: SearchResultItem[];
  relatedResults: SearchResultItem[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  onPreview: (item: SearchResultItem) => void;
}

export const SearchResultList: React.FC<SearchResultListProps> = ({
  primaryResults,
  relatedResults,
  selectedId,
  onSelect,
  onPreview,
}) => {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
      {primaryResults.map((r) => (
        <ResultCard
          key={r.id}
          item={r}
          selected={r.id === selectedId}
          onSelect={() => onSelect(r.id)}
          onPreview={() => onPreview(r)}
        />
      ))}
      {relatedResults.length > 0 && (
        <div style={{ marginTop: '16px' }}>
          <div
            style={{
              fontSize: 'var(--text-xs)',
              fontWeight: 600,
              color: 'var(--color-muted)',
              marginBottom: '8px',
              textTransform: 'uppercase',
              letterSpacing: '0.05em',
            }}
          >
            Related semantic matches
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
            {relatedResults.map((r) => (
              <ResultCard
                key={r.id}
                item={r}
                selected={r.id === selectedId}
                onSelect={() => onSelect(r.id)}
                onPreview={() => onPreview(r)}
              />
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
