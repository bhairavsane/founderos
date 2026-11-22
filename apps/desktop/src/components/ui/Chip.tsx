import React from 'react';

export type ChipVariant = 'default' | 'accent' | 'success' | 'warning' | 'danger';

export interface ChipProps extends React.HTMLAttributes<HTMLDivElement> {
  variant?: ChipVariant;
  interactive?: boolean;
  onRemove?: () => void;
  icon?: React.ReactNode;
}

const variantStyles: Record<ChipVariant, React.CSSProperties> = {
  default: {
    background: 'var(--color-surface)',
    border: '1px solid var(--color-hairline)',
    color: 'var(--color-secondary)',
  },
  accent: {
    background: 'var(--color-accent-subtle)',
    border: '1px solid rgba(245, 158, 11, 0.25)',
    color: 'var(--color-accent)',
  },
  success: {
    background: 'var(--color-success-subtle)',
    border: '1px solid rgba(16, 185, 129, 0.25)',
    color: 'var(--color-success)',
  },
  warning: {
    background: 'var(--color-warning-subtle)',
    border: '1px solid rgba(245, 158, 11, 0.25)',
    color: 'var(--color-warning)',
  },
  danger: {
    background: 'var(--color-danger-subtle)',
    border: '1px solid rgba(229, 72, 77, 0.25)',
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
      padding: '3px 9px',
      borderRadius: 'var(--radius-full)',
      fontSize: 'var(--text-xs)',
      fontFamily: 'var(--font-sans)',
      fontWeight: 'var(--font-medium)',
      cursor: interactive ? 'pointer' : 'default',
      userSelect: 'none',
      outline: 'none',
      transition: 'background var(--duration-micro), border-color var(--duration-micro)',
      ...variantStyles[variant],
      ...style,
    }}
    onFocus={(e) => {
      if (interactive) e.currentTarget.style.boxShadow = 'var(--color-focus-ring)';
    }}
    onBlur={(e) => {
      if (interactive) e.currentTarget.style.boxShadow = 'none';
    }}
  >
    {icon}
    {children}
  </div>
);
