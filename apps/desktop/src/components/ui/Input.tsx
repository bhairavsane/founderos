import React from 'react';

export interface InputProps extends React.InputHTMLAttributes<HTMLInputElement> {
  error?: string;
  leftElement?: React.ReactNode;
  rightElement?: React.ReactNode;
}

export const Input = React.forwardRef<HTMLInputElement, InputProps>(({
  error,
  leftElement,
  rightElement,
  disabled,
  style,
  onFocus,
  onBlur,
  ...props
}, ref) => {
  const [isFocused, setIsFocused] = React.useState(false);

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '4px', width: '100%' }}>
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          gap: '8px',
          background: 'var(--color-surface)',
          border: error ? '1px solid var(--color-danger)' : isFocused ? '1px solid var(--color-accent)' : '1px solid var(--color-hairline)',
          boxShadow: isFocused ? 'var(--color-focus-ring)' : 'none',
          borderRadius: 'var(--radius-sm)',
          padding: '0 12px',
          height: '36px',
          transition: 'border-color var(--duration-micro), box-shadow var(--duration-micro)',
          opacity: disabled ? 0.45 : 1,
        }}
      >
        {leftElement}
        <input
          ref={ref}
          disabled={disabled}
          style={{
            flex: 1,
            background: 'transparent',
            border: 'none',
            outline: 'none',
            color: 'var(--color-text)',
            fontFamily: 'var(--font-sans)',
            fontSize: 'var(--text-sm)',
            width: '100%',
            ...style,
          }}
          onFocus={(e) => {
            setIsFocused(true);
            onFocus?.(e);
          }}
          onBlur={(e) => {
            setIsFocused(false);
            onBlur?.(e);
          }}
          {...props}
        />
        {rightElement}
      </div>
      {error && (
        <span style={{ fontSize: 'var(--text-xs)', color: 'var(--color-danger)' }}>
          {error}
        </span>
      )}
    </div>
  );
});

Input.displayName = 'Input';
