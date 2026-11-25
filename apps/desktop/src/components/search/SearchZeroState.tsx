import React from 'react';
import { Kbd } from '../ui/Kbd';

interface SearchZeroStateProps {
  onSelectQuery: (query: string) => void;
  recentSearches: string[];
  onClearRecents: () => void;
  shortcutPrefix: string;
}

const SUGGESTIONS = [
  'Financial reports',
  'Architecture diagrams',
  'Rust source files',
  'Board minutes',
];

export const SearchZeroState: React.FC<SearchZeroStateProps> = ({
  onSelectQuery,
  recentSearches,
  onClearRecents,
  shortcutPrefix,
}) => {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '32px', marginTop: '16px' }}>
      {/* Suggestions */}
      <div>
        <div
          style={{
            fontSize: 'var(--text-xs)',
            fontWeight: 'var(--font-semibold)',
            color: 'var(--color-muted)',
            textTransform: 'uppercase',
            letterSpacing: '0.05em',
            marginBottom: '12px',
          }}
        >
          Suggested queries
        </div>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: '8px' }}>
          {SUGGESTIONS.map((suggestion) => (
            <button
              key={suggestion}
              onClick={() => onSelectQuery(suggestion)}
              style={{
                background: 'var(--color-surface)',
                border: '1px solid var(--color-hairline)',
                borderRadius: 'var(--radius-full)',
                padding: '8px 16px',
                fontSize: 'var(--text-sm)',
                color: 'var(--color-text)',
                cursor: 'pointer',
                transition: 'background var(--duration-micro), border-color var(--duration-micro)',
              }}
            >
              {suggestion}
            </button>
          ))}
        </div>
      </div>

      {/* Recent Searches */}
      {recentSearches.length > 0 && (
        <div>
          <div
            style={{
              display: 'flex',
              justifyContent: 'space-between',
              alignItems: 'center',
              marginBottom: '12px',
            }}
          >
            <span
              style={{
                fontSize: 'var(--text-xs)',
                fontWeight: 'var(--font-semibold)',
                color: 'var(--color-muted)',
                textTransform: 'uppercase',
                letterSpacing: '0.05em',
              }}
            >
              Recent searches
            </span>
            <button
              onClick={onClearRecents}
              style={{
                background: 'transparent',
                border: 'none',
                color: 'var(--color-muted)',
                fontSize: 'var(--text-xs)',
                cursor: 'pointer',
                padding: '2px 6px',
              }}
            >
              Clear
            </button>
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
            {recentSearches.map((item, idx) => (
              <button
                key={idx}
                onClick={() => onSelectQuery(item)}
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: '8px',
                  background: 'transparent',
                  border: 'none',
                  padding: '8px 12px',
                  borderRadius: 'var(--radius-sm)',
                  fontSize: 'var(--text-sm)',
                  color: 'var(--color-secondary)',
                  textAlign: 'left',
                  cursor: 'pointer',
                  width: '100%',
                }}
              >
                <span>{item}</span>
              </button>
            ))}
          </div>
        </div>
      )}

      {/* Keyboard Shortcuts Footer */}
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          gap: '16px',
          paddingTop: '16px',
          borderTop: '1px solid var(--color-hairline)',
          fontSize: 'var(--text-xs)',
          color: 'var(--color-muted)',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '4px' }}>
          <Kbd>↑</Kbd>
          <Kbd>↓</Kbd>
          <span>Navigate</span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '4px' }}>
          <Kbd>Enter</Kbd>
          <span>Open</span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '4px' }}>
          <Kbd>Space</Kbd>
          <span>Preview (in list)</span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '4px' }}>
          <Kbd>{shortcutPrefix}+Y</Kbd>
          <span>Preview (in input)</span>
        </div>
      </div>
    </div>
  );
};
