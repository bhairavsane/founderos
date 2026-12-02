import React from 'react';
import { ArrowUpRight } from 'lucide-react';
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
    <div style={{ display: 'flex', flexDirection: 'column', gap: '28px', marginTop: '12px' }}>
      {/* Atmospheric Suggestion Stage (Ref 1 & 2) */}
      <div
        style={{
          background: 'var(--aura-aqua-peach)',
          border: '1px solid rgba(255, 255, 255, 0.85)',
          borderRadius: 'var(--radius-xl)',
          padding: '24px',
          boxShadow: 'var(--shadow-raised)',
          display: 'flex',
          flexDirection: 'column',
          gap: '16px',
        }}
      >
        <div style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', fontWeight: 500 }}>
          Try searching for
        </div>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(200px, 1fr))', gap: '10px' }}>
          {SUGGESTIONS.map((item) => (
            <button
              key={item.label}
              onClick={() => onSelectQuery(item.label)}
              style={{
                background: 'rgba(255, 255, 255, 0.86)',
                backdropFilter: 'blur(16px)',
                border: '1px solid rgba(255, 255, 255, 0.9)',
                borderRadius: 'var(--radius-lg)',
                padding: '14px 16px',
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                gap: '10px',
                textAlign: 'left',
                cursor: 'pointer',
                boxShadow: '0 4px 14px rgba(17, 19, 23, 0.03)',
              }}
            >
              <div>
                <div style={{ fontSize: 'var(--text-sm)', fontWeight: 500, color: 'var(--color-text)' }}>
                  {item.label}
                </div>
                <div style={{ fontSize: '11px', color: 'var(--color-secondary)', marginTop: '2px' }}>
                  {item.hint}
                </div>
              </div>
              <span
                style={{
                  width: '28px',
                  height: '28px',
                  borderRadius: '50%',
                  background: 'var(--color-canvas)',
                  display: 'inline-flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  color: 'var(--color-text)',
                  flexShrink: 0,
                }}
              >
                <ArrowUpRight size={13} />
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
