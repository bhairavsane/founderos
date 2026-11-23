import React from 'react';

export type ChipVariant = 'default' | 'selected' | 'accent' | 'success' | 'warning' | 'danger';

export interface ChipProps extends React.HTMLAttributes<HTMLDivElement> {
  variant?: ChipVariant;
  interactive?: boolean;
  onRemove?: () => void;
  icon?: React.ReactNode;
}

const variantStyles: Record<ChipVariant, React.CSSProperties> = {
  default: {
    background: 'var(--color-surface)',
    border: 'none',
    color: 'var(--color-secondary)',
  },
  selected: {
    background: 'var(--color-panel)',
    border: 'none',
    color: 'var(--color-text)',
    boxShadow: '0 1px 3px rgba(0, 0, 0, 0.25)',
  },
  accent: {
    background: 'var(--color-accent-subtle)',
    border: 'none',
    color: 'var(--color-accent)',
  },
  success: {
    background: 'var(--color-success-subtle)',
    border: 'none',
    color: 'var(--color-success)',
  },
  warning: {
    background: 'var(--color-warning-subtle)',
    border: 'none',
    color: 'var(--color-warning)',
  },
  danger: {
    background: 'var(--color-danger-subtle)',
    border: 'none',
    color: 'var(--color-danger)',
  },
};

export const Chip: React.FC<ChipProps> = ({
  variant = 'default',
  interactive = false,
  icon,
  children,
  style,
  onClick,
  ...props
}) => (
  <div
    {...props}
    onClick={onClick}
    role={interactive ? 'button' : undefined}
    tabIndex={interactive ? 0 : undefined}
    style={{
      display: 'inline-flex',
      alignItems: 'center',
      gap: '6px',
      padding: '4px 10px',
      borderRadius: 'var(--radius-full)',
      fontSize: 'var(--text-xs)',
      fontFamily: 'var(--font-sans)',
      fontWeight: 'var(--font-medium)',
      cursor: interactive ? 'pointer' : 'default',
      userSelect: 'none',
      outline: 'none',
      transition: 'background var(--duration-micro), color var(--duration-micro)',
      ...variantStyles[variant],
      ...style,
    }}
    onFocus={(e) => {
      if (interactive) e.currentTarget.style.boxShadow = 'var(--color-focus-ring)';
    }}
    onBlur={(e) => {
      if (interactive) e.currentTarget.style.boxShadow = variant === 'selected' ? '0 1px 3px rgba(0, 0, 0, 0.25)' : 'none';
    }}
  >
    {icon}
    {children}
  </div>
);
