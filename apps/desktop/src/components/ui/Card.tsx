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
  const [isHovered, setIsHovered] = React.useState(false);

  const getBackground = () => {
    switch (variant) {
      case 'panel': return 'var(--color-panel)';
      case 'subtle': return 'rgba(255, 255, 255, 0.78)';
      case 'surface':
      default:
        return 'var(--color-surface)';
    }
  };

  return (
    <div
      {...props}
      tabIndex={interactive ? 0 : undefined}
      onMouseEnter={(e) => { if (interactive) setIsHovered(true); props.onMouseEnter?.(e); }}
      onMouseLeave={(e) => { if (interactive) setIsHovered(false); props.onMouseLeave?.(e); }}
      style={{
        background: getBackground(),
        border: interactive && isHovered ? '1px solid var(--color-hairline-highlight)' : '1px solid var(--color-hairline)',
        boxShadow: interactive && isHovered ? 'var(--shadow-hover)' : 'var(--shadow-raised)',
        borderRadius: 'var(--radius-lg)',
        padding: 'var(--space-6)',
        cursor: interactive ? 'pointer' : 'default',
        transition: 'background var(--duration-micro) var(--ease-out), border-color var(--duration-micro) var(--ease-out), box-shadow var(--duration-micro) var(--ease-out)',
        outline: 'none',
        ...style,
      }}
    >
      {children}
    </div>
  );
};
