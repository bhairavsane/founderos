import React from 'react';
import { SearchResultItem } from '../../types';
import { ResultCard } from '../ResultCard';

interface SearchResultListProps {
  primaryResults: SearchResultItem[];
  relatedResults: SearchResultItem[];
  selectedId: string | null;
  highlightQuery?: string;
  onSelect: (id: string) => void;
  onHover?: () => void;
  onPreview: (item: SearchResultItem) => void;
  onPin?: (item: SearchResultItem) => void;
}

export const SearchResultList: React.FC<SearchResultListProps> = ({
  primaryResults,
  relatedResults,
  selectedId,
  highlightQuery,
  onSelect,
  onHover,
  onPreview,
  onPin,
}) => {
  const maxScore = Math.max(
    ...primaryResults.map((r) => r.score),
    ...relatedResults.map((r) => r.score),
    0.001
  );

  return (
    <div onMouseEnter={onHover} onMouseMove={onHover} style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
      {primaryResults.map((r) => (
        <ResultCard
          key={r.id}
          item={r}
          selected={r.id === selectedId}
          maxScore={maxScore}
          highlightQuery={highlightQuery}
          onSelect={() => onSelect(r.id)}
          onPreview={() => onPreview(r)}
          onPin={onPin ? () => onPin(r) : undefined}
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
                maxScore={maxScore}
                highlightQuery={highlightQuery}
                onSelect={() => onSelect(r.id)}
                onPreview={() => onPreview(r)}
                onPin={onPin ? () => onPin(r) : undefined}
              />
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
