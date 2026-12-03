import React, { useRef, useEffect } from 'react';
import { ArrowRight, Square } from 'lucide-react';

interface AskInputBarProps {
  value: string;
  onChange: (val: string) => void;
  onSubmit: () => void;
  onCancel: () => void;
  isStreaming: boolean;
  placeholder?: string;
}

export const AskInputBar: React.FC<AskInputBarProps> = ({
  value,
  onChange,
  onSubmit,
  onCancel,
  isStreaming,
  placeholder = 'Ask anything about your meetings, documents, or notes...',
}) => {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      if (isStreaming) onCancel();
      else onSubmit();
    }
  };

  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: '10px',
        background: 'var(--color-surface)',
        border: '1px solid var(--color-hairline)',
        borderRadius: 'var(--radius-full)',
        padding: '6px 6px 6px 22px',
        height: '54px',
        boxShadow: '0 8px 28px -8px rgba(17, 19, 23, 0.06)',
        width: '100%',
        boxSizing: 'border-box',
      }}
    >
      <input
        ref={inputRef}
        type="text"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={handleKeyDown}
        placeholder={placeholder}
        style={{
          flex: 1,
          background: 'transparent',
          border: 'none',
          outline: 'none',
          color: 'var(--color-text)',
          fontSize: '14.5px',
          fontFamily: 'var(--font-sans)',
        }}
      />
      {isStreaming ? (
        <button
          type="button"
          onClick={onCancel}
          aria-label="Stop"
          style={{
            display: 'inline-flex',
            alignItems: 'center',
            gap: '6px',
            height: '40px',
            padding: '0 16px',
            borderRadius: 'var(--radius-full)',
            border: 'none',
            background: '#FEE2E2',
            color: '#DC2626',
            fontSize: '12px',
            fontWeight: 500,
            cursor: 'pointer',
          }}
        >
          <Square size={12} />
          <span>Stop</span>
        </button>
      ) : (
        <button
          type="button"
          onClick={onSubmit}
          disabled={!value.trim()}
          aria-label="Ask"
          className={value.trim() ? 'nodra-btn-luminous' : undefined}
          style={{
            width: '40px',
            height: '40px',
            borderRadius: '50%',
            border: 'none',
            background: value.trim() ? '#111317' : 'var(--color-panel)',
            color: value.trim() ? '#FFFFFF' : 'var(--color-secondary)',
            display: 'inline-flex',
            alignItems: 'center',
            justifyContent: 'center',
            cursor: value.trim() ? 'pointer' : 'not-allowed',
            transition: 'background var(--duration-micro), transform var(--duration-micro)',
            flexShrink: 0,
          }}
        >
          <ArrowRight size={17} />
        </button>
      )}
    </div>
  );
};
