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
        border: isFocused ? '1px solid var(--color-accent)' : '1px solid var(--color-hairline)',
        boxShadow: isFocused ? 'var(--color-focus-ring)' : 'none',
        borderRadius: isLarge ? 'var(--radius-xl)' : 'var(--radius-md)',
        padding: isLarge ? '0 20px' : '0 12px',
        height: isLarge ? '52px' : '38px',
        width: '100%',
        transition: 'border-color var(--duration-micro), box-shadow var(--duration-micro), background var(--duration-micro)',
      }}
    >
      <Search
        size={isLarge ? 20 : 16}
        strokeWidth={1.5}
        style={{ color: isFocused ? 'var(--color-accent)' : 'var(--color-secondary)', flexShrink: 0 }}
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
          fontSize: isLarge ? 'var(--text-md)' : 'var(--text-sm)',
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
            background: 'transparent',
            border: 'none',
            color: 'var(--color-secondary)',
            cursor: 'pointer',
            padding: '4px',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            borderRadius: 'var(--radius-full)',
          }}
        >
          <X size={14} strokeWidth={1.5} />
        </button>
      )}
      {!hasValue && shortcutHint && (
        <Kbd>{shortcutHint}</Kbd>
      )}
    </div>
  );
});

SearchField.displayName = 'SearchField';
