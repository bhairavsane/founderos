import React from 'react';
import { Search, X } from 'lucide-react';
import { Kbd } from './Kbd';

export interface SearchFieldProps extends React.InputHTMLAttributes<HTMLInputElement> {
  onClear?: () => void;
  shortcutHint?: string | null;
  sizeVariant?: 'default' | 'large';
}

export const SearchField = React.forwardRef<HTMLInputElement, SearchFieldProps>(({
  value,
  onChange,
  onClear,
  shortcutHint = null,
  sizeVariant = 'default',
  placeholder = 'Search...',
  style,
  ...props
}, ref) => {
  const [isFocused, setIsFocused] = React.useState(false);
  const hasValue = Boolean(value && String(value).length > 0);
  const isLarge = sizeVariant === 'large';

  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: isLarge ? '12px' : '8px',
        background: 'var(--color-surface)',
        border: isFocused ? '1px solid var(--color-hairline-highlight)' : '1px solid var(--color-hairline)',
        boxShadow: isFocused
          ? '0 12px 32px -10px rgba(17, 19, 23, 0.08)'
          : '0 4px 20px -6px rgba(17, 19, 23, 0.04)',
        borderRadius: 'var(--radius-full)',
        padding: isLarge ? '0 22px' : '0 14px',
        height: isLarge ? '54px' : '40px',
        width: '100%',
        transition: 'border-color var(--duration-micro), box-shadow var(--duration-micro)',
      }}
    >
      <Search
        size={isLarge ? 19 : 15}
        strokeWidth={1.75}
        style={{ color: isFocused ? 'var(--color-text)' : 'var(--color-secondary)', flexShrink: 0 }}
      />
      <input
        ref={ref}
        type="text"
        value={value}
        onChange={onChange}
        placeholder={placeholder}
        style={{
          flex: 1,
          background: 'transparent',
          border: 'none',
          outline: 'none',
          color: 'var(--color-text)',
          fontFamily: 'var(--font-sans)',
          fontSize: isLarge ? '15px' : 'var(--text-sm)',
          width: '100%',
          ...style,
        }}
        onFocus={() => setIsFocused(true)}
        onBlur={() => setIsFocused(false)}
        {...props}
      />
      {hasValue && onClear && (
        <button
          type="button"
          onClick={onClear}
          aria-label="Clear search"
          style={{
            background: 'var(--color-panel)',
            border: 'none',
            color: 'var(--color-secondary)',
            cursor: 'pointer',
            width: '24px',
            height: '24px',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            borderRadius: 'var(--radius-full)',
          }}
        >
          <X size={13} strokeWidth={1.75} />
        </button>
      )}
      {!hasValue && shortcutHint && (
        <Kbd>{shortcutHint}</Kbd>
      )}
    </div>
  );
});

SearchField.displayName = 'SearchField';
