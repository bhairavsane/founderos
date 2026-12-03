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
        padding: '4px',
        background: 'rgba(255, 255, 255, 0.78)',
        border: '1px solid var(--color-hairline)',
        borderRadius: 'var(--radius-full)',
        gap: '4px',
        boxShadow: '0 2px 10px rgba(17, 19, 23, 0.03)',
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
              padding: isSm ? '4px 12px' : '6px 16px',
              fontSize: isSm ? 'var(--text-xs)' : 'var(--text-sm)',
              fontFamily: 'var(--font-sans)',
              fontWeight: isSelected ? 'var(--font-medium)' : 'var(--font-regular)',
              color: isSelected ? '#FFFFFF' : 'var(--color-secondary)',
              background: isSelected ? '#111317' : 'transparent',
              border: 'none',
              borderRadius: 'var(--radius-full)',
              cursor: 'pointer',
              transition: 'background var(--duration-micro), color var(--duration-micro)',
            }}
          >
            <span>{option.label}</span>
            {option.badge !== undefined && (
              <span
                style={{
                  fontSize: '11px',
                  padding: '1px 6px',
                  borderRadius: 'var(--radius-full)',
                  background: isSelected ? 'rgba(255, 255, 255, 0.2)' : 'var(--color-panel)',
                  color: isSelected ? '#FFFFFF' : 'var(--color-secondary)',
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
