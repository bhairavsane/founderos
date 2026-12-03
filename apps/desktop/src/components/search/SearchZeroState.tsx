import React from 'react';
import { Kbd } from '../ui/Kbd';

interface SearchZeroStateProps {
  onSelectQuery: (query: string) => void;
  recentSearches: string[];
  onClearRecents: () => void;
  shortcutPrefix: string;
}

const SUGGESTIONS = [
  { label: 'Financial reports', hint: 'PDFs & spreadsheets' },
  { label: 'Product design slides', hint: 'Decks & screenshots' },
  { label: 'Customer call notes', hint: 'Audio & video' },
  { label: 'Board minutes', hint: 'Documents' },
];

export const SearchZeroState: React.FC<SearchZeroStateProps> = ({
  onSelectQuery,
  recentSearches,
  onClearRecents,
  shortcutPrefix,
}) => {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '24px', marginTop: '6px' }}>
      <div>
        <div style={{ fontSize: 'var(--text-xs)', fontWeight: 500, color: 'var(--color-secondary)', marginBottom: '10px' }}>
          Try searching for
        </div>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: '8px' }}>
          {SUGGESTIONS.map((item) => (
            <button
              key={item.label}
              type="button"
              onClick={() => onSelectQuery(item.label)}
              style={{
                background: 'var(--color-surface)',
                border: '1px solid var(--color-hairline)',
                borderRadius: 'var(--radius-full)',
                padding: '8px 16px',
                display: 'inline-flex',
                alignItems: 'center',
                gap: '8px',
                cursor: 'pointer',
                boxShadow: '0 2px 6px rgba(17, 19, 23, 0.02)',
                transition: 'border-color var(--duration-micro) var(--ease-out), background var(--duration-micro) var(--ease-out)',
              }}
              onMouseEnter={(e) => {
                e.currentTarget.style.borderColor = 'var(--color-hairline-highlight)';
                e.currentTarget.style.background = 'var(--color-surface-hover)';
              }}
              onMouseLeave={(e) => {
                e.currentTarget.style.borderColor = 'var(--color-hairline)';
                e.currentTarget.style.background = 'var(--color-surface)';
              }}
            >
              <span style={{ fontSize: 'var(--text-xs)', fontWeight: 500, color: 'var(--color-text)' }}>
                {item.label}
              </span>
              <span style={{ fontSize: '11px', color: 'var(--color-secondary)' }}>
                · {item.hint}
              </span>
            </button>
          ))}
        </div>
      </div>

      {/* Recent Searches */}
      {recentSearches.length > 0 && (
        <div>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '10px' }}>
            <span style={{ fontSize: 'var(--text-xs)', fontWeight: 500, color: 'var(--color-secondary)' }}>
              Recent searches
            </span>
            <button
              onClick={onClearRecents}
              style={{
                background: 'transparent',
                border: 'none',
                color: 'var(--color-secondary)',
                fontSize: 'var(--text-xs)',
                cursor: 'pointer',
                padding: '2px 8px',
              }}
            >
              Clear
            </button>
          </div>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: '8px' }}>
            {recentSearches.map((item, idx) => (
              <button
                key={idx}
                onClick={() => onSelectQuery(item)}
                style={{
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: '6px',
                  background: 'var(--color-surface)',
                  border: '1px solid var(--color-hairline)',
                  padding: '6px 14px',
                  borderRadius: 'var(--radius-full)',
                  fontSize: 'var(--text-xs)',
                  color: 'var(--color-text)',
                  cursor: 'pointer',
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
          flexWrap: 'wrap',
          alignItems: 'center',
          gap: '16px',
          paddingTop: '14px',
          borderTop: '1px solid var(--color-hairline)',
          fontSize: 'var(--text-xs)',
          color: 'var(--color-secondary)',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '4px' }}>
          <Kbd>↑</Kbd>
          <Kbd>↓</Kbd>
          <span>Select</span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '4px' }}>
          <Kbd>Enter</Kbd>
          <span>Open</span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '4px' }}>
          <Kbd>Space</Kbd>
          <span>Quick preview</span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '4px' }}>
          <Kbd>{shortcutPrefix}+Y</Kbd>
          <span>Preview from search bar</span>
        </div>
      </div>
    </div>
  );
};
