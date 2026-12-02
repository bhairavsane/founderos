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
      case 'subtle': return 'rgba(255, 255, 255, 0.65)';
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
        border: '1px solid var(--color-hairline)',
        boxShadow: 'var(--shadow-raised)',
        borderRadius: 'var(--radius-lg)',
        padding: 'var(--space-6)',
        cursor: interactive ? 'pointer' : 'default',
        transition: 'background var(--duration-micro), transform var(--duration-micro), box-shadow var(--duration-micro)',
        outline: 'none',
        ...style,
      }}
    >
      {children}
    </div>
  );
};
