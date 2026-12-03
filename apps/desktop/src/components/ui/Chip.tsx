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
    border: '1px solid var(--color-hairline)',
    color: 'var(--color-secondary)',
  },
  selected: {
    background: '#111317',
    border: '1px solid #111317',
    color: '#FFFFFF',
    boxShadow: '0 2px 8px rgba(17, 19, 23, 0.12)',
  },
  accent: {
    background: 'var(--color-accent-subtle)',
    border: '1px solid rgba(14, 90, 71, 0.14)',
    color: 'var(--color-success)',
  },
  success: {
    background: 'var(--color-success-subtle)',
    border: '1px solid rgba(14, 90, 71, 0.16)',
    color: 'var(--color-success)',
  },
  warning: {
    background: 'var(--color-warning-subtle)',
    border: '1px solid rgba(133, 77, 14, 0.16)',
    color: 'var(--color-warning)',
  },
  danger: {
    background: 'var(--color-danger-subtle)',
    border: '1px solid rgba(185, 28, 28, 0.16)',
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
      padding: '5px 12px',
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
  >
    {icon}
    {children}
  </div>
);
