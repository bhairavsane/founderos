import React, { useRef, useEffect } from 'react';
import { Sparkles } from '../Icons';
import { Button } from '../ui/Button';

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
  placeholder = 'Ask FounderOS about meetings, decisions, financials, or code...',
}) => {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      if (isStreaming) {
        onCancel();
      } else {
        onSubmit();
      }
    }
  };

  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: '8px',
        background: 'var(--color-surface)',
        border: '1px solid var(--color-hairline)',
        borderRadius: 'var(--radius-xl)',
        padding: '6px 8px 6px 16px',
        boxShadow: 'var(--shadow-raised)',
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
          fontSize: 'var(--text-sm)',
          fontFamily: 'var(--font-sans)',
        }}
      />
      {isStreaming ? (
        <Button variant="secondary" onClick={onCancel} style={{ borderRadius: 'var(--radius-full)', padding: '6px 14px' }}>
          Stop
        </Button>
      ) : (
        <Button
          variant="primary"
          onClick={onSubmit}
          disabled={!value.trim()}
          style={{ borderRadius: 'var(--radius-full)', padding: '6px 16px' }}
        >
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: '6px' }}>
            <Sparkles size={14} />
            Ask
          </span>
        </Button>
      )}
    </div>
  );
};
