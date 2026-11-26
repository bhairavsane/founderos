import React, { useRef, useEffect } from 'react';
import { Search, Sparkles } from '../Icons';
import { SegmentedControl } from '../ui/SegmentedControl';
import { formatShortcut } from '../../utils/platform';

export type UnifiedMode = 'auto' | 'search' | 'ask';

interface HomeUnifiedInputProps {
  query: string;
  onChangeQuery: (q: string) => void;
  onSubmit: () => void;
  mode: UnifiedMode;
  onChangeMode: (m: UnifiedMode) => void;
  isStreaming?: boolean;
  onCancelStream?: () => void;
  placeholder?: string;
}

const MODE_OPTIONS = [
  { value: 'auto' as UnifiedMode, label: 'Auto' },
  { value: 'search' as UnifiedMode, label: 'Search' },
  { value: 'ask' as UnifiedMode, label: 'Ask' },
];

export const HomeUnifiedInput: React.FC<HomeUnifiedInputProps> = ({
  query,
  onChangeQuery,
  onSubmit,
  mode,
  onChangeMode,
  isStreaming = false,
  onCancelStream,
  placeholder = 'Search files or ask a question...',
}) => {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
    const handleFocusSearch = () => {
      inputRef.current?.focus();
      inputRef.current?.select();
    };
    window.addEventListener('founderos:focus-search', handleFocusSearch);
    return () => window.removeEventListener('founderos:focus-search', handleFocusSearch);
  }, []);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      if (isStreaming && onCancelStream) {
        onCancelStream();
      } else {
        onSubmit();
      }
    }
  };

  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        gap: '12px',
        background: 'var(--color-surface)',
        border: '1px solid var(--color-hairline)',
        borderRadius: '24px',
        padding: '16px 20px',
        boxShadow: 'var(--shadow-raised)',
        width: '100%',
        boxSizing: 'border-box',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
        <div style={{ color: 'var(--color-secondary)', flexShrink: 0 }}>
          {mode === 'ask' ? <Sparkles size={20} /> : <Search size={20} />}
        </div>
        <input
          ref={inputRef}
          type="text"
          value={query}
          onChange={(e) => onChangeQuery(e.target.value)}
          onKeyDown={handleKeyDown}
          placeholder={placeholder}
          style={{
            flex: 1,
            background: 'transparent',
            border: 'none',
            outline: 'none',
            fontSize: 'var(--text-base)',
            color: 'var(--color-text)',
            fontFamily: 'var(--font-sans)',
          }}
        />
        {isStreaming ? (
          <button
            onClick={onCancelStream}
            style={{
              padding: '6px 14px',
              borderRadius: 'var(--radius-full)',
              background: 'var(--color-panel)',
              border: '1px solid var(--color-hairline)',
              color: 'var(--color-text)',
              fontSize: 'var(--text-xs)',
              cursor: 'pointer',
            }}
          >
            Stop
          </button>
        ) : (
          <button
            onClick={onSubmit}
            disabled={!query.trim()}
            style={{
              padding: '8px 16px',
              borderRadius: 'var(--radius-full)',
              background: query.trim() ? 'var(--color-accent)' : 'var(--color-hairline)',
              border: 'none',
              color: query.trim() ? '#18181b' : 'var(--color-secondary)',
              fontSize: 'var(--text-xs)',
              fontWeight: 600,
              cursor: query.trim() ? 'pointer' : 'default',
              transition: 'background var(--duration-micro)',
            }}
          >
            {mode === 'ask' ? 'Ask' : mode === 'search' ? 'Search' : 'Go'}
          </button>
        )}
      </div>

      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', paddingTop: '8px', borderTop: '1px solid var(--color-hairline)' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          <span style={{ fontSize: '11px', color: 'var(--color-muted)', fontWeight: 500 }}>Mode:</span>
          <SegmentedControl size="sm" options={MODE_OPTIONS} value={mode} onChange={onChangeMode} />
        </div>
        <span style={{ fontSize: '11px', color: 'var(--color-muted)' }}>
          {formatShortcut('K')} to focus
        </span>
      </div>
    </div>
  );
};
