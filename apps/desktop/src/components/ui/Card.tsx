import React from 'react';

export interface CardProps extends React.HTMLAttributes<HTMLDivElement> {
  variant?: 'surface' | 'panel' | 'subtle';
  interactive?: boolean;
}

export const Card: React.FC<CardProps> = ({
  variant = 'surface',
  interactive = false,
  children,
  style,
  ...props
}) => {
  const getBackground = () => {
    switch (variant) {
      case 'panel': return 'var(--color-panel)';
      case 'subtle': return 'rgba(255, 255, 255, 0.02)';
      case 'surface':
      default:
        return 'var(--color-surface)';
    }
  };

  return (
    <div
      {...props}
      tabIndex={interactive ? 0 : undefined}
      style={{
        background: getBackground(),
        border: 'none',
        boxShadow: 'inset 0 1px 0 0 rgba(255, 255, 255, 0.04)',
        borderRadius: 'var(--radius-md)',
        padding: 'var(--space-5)',
        cursor: interactive ? 'pointer' : 'default',
        transition: 'background var(--duration-micro), transform var(--duration-micro)',
        outline: 'none',
        ...style,
      }}
      onFocus={(e) => {
        if (interactive) e.currentTarget.style.boxShadow = 'var(--color-focus-ring)';
      }}
      onBlur={(e) => {
        if (interactive) e.currentTarget.style.boxShadow = 'inset 0 1px 0 0 rgba(255, 255, 255, 0.04)';
      }}
    >
      {children}
    </div>
  );
};
