import React from 'react';

export interface SegmentOption<T extends string = string> {
  value: T;
  label: string;
  badge?: string | number;
}

export interface SegmentedControlProps<T extends string = string> {
  options: SegmentOption<T>[];
  value: T;
  onChange: (value: T) => void;
  size?: 'sm' | 'md';
}

export function SegmentedControl<T extends string = string>({
  options,
  value,
  onChange,
  size = 'md',
}: SegmentedControlProps<T>): React.ReactElement {
  const isSm = size === 'sm';

  return (
    <div
      role="tablist"
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        padding: '3px',
        background: 'var(--color-surface)',
        border: '1px solid var(--color-hairline)',
        borderRadius: 'var(--radius-sm)',
        gap: '2px',
      }}
    >
      {options.map((option) => {
        const isSelected = option.value === value;
        return (
          <button
            key={option.value}
            role="tab"
            aria-selected={isSelected}
            onClick={() => onChange(option.value)}
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: '6px',
              padding: isSm ? '3px 8px' : '5px 12px',
              fontSize: isSm ? 'var(--text-xs)' : 'var(--text-sm)',
              fontFamily: 'var(--font-sans)',
              fontWeight: isSelected ? 'var(--font-medium)' : 'var(--font-regular)',
              color: isSelected ? 'var(--color-text)' : 'var(--color-secondary)',
              background: isSelected ? 'var(--color-panel)' : 'transparent',
              border: isSelected ? '1px solid var(--color-hairline)' : '1px solid transparent',
              borderRadius: '6px',
              cursor: 'pointer',
              transition: 'background var(--duration-micro), color var(--duration-micro)',
              outline: 'none',
              boxShadow: isSelected ? '0 1px 3px rgba(0,0,0,0.3)' : 'none',
            }}
            onFocus={(e) => { e.currentTarget.style.boxShadow = 'var(--color-focus-ring)'; }}
            onBlur={(e) => {
              e.currentTarget.style.boxShadow = isSelected ? '0 1px 3px rgba(0,0,0,0.3)' : 'none';
            }}
          >
            <span>{option.label}</span>
            {option.badge !== undefined && (
              <span
                style={{
                  fontSize: '11px',
                  padding: '1px 5px',
                  borderRadius: 'var(--radius-full)',
                  background: isSelected ? 'var(--color-hairline-highlight)' : 'var(--color-hairline)',
                  color: 'var(--color-secondary)',
                }}
              >
                {option.badge}
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}
