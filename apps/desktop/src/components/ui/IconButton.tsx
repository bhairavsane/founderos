import React from 'react';

export type IconButtonVariant = 'ghost' | 'secondary' | 'subtle';
export type IconButtonSize = 'sm' | 'md' | 'lg';

export interface IconButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: IconButtonVariant;
  size?: IconButtonSize;
  icon: React.ReactNode;
  'aria-label': string;
}

const sizeStyles: Record<IconButtonSize, React.CSSProperties> = {
  sm: { width: '28px', height: '28px', borderRadius: 'var(--radius-sm)' },
  md: { width: '34px', height: '34px', borderRadius: 'var(--radius-sm)' },
  lg: { width: '40px', height: '40px', borderRadius: 'var(--radius-md)' },
};

export const IconButton: React.FC<IconButtonProps> = ({
  variant = 'ghost',
  size = 'md',
  icon,
  disabled,
  style,
  ...props
}) => {
  const [isHovered, setIsHovered] = React.useState(false);
  const [isPressed, setIsPressed] = React.useState(false);

  const getVariantStyle = (): React.CSSProperties => {
    switch (variant) {
      case 'secondary':
        return {
          background: isHovered ? 'var(--color-surface-hover)' : 'var(--color-surface)',
          border: '1px solid var(--color-hairline)',
          color: 'var(--color-text)',
        };
      case 'subtle':
        return {
          background: isHovered ? 'var(--color-hairline-highlight)' : 'var(--color-hairline)',
          border: 'none',
          color: 'var(--color-text)',
        };
      case 'ghost':
      default:
        return {
          background: isHovered ? 'var(--color-surface-hover)' : 'transparent',
          border: 'none',
          color: isHovered ? 'var(--color-text)' : 'var(--color-secondary)',
        };
    }
  };

  return (
    <button
      {...props}
      disabled={disabled}
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        justifyContent: 'center',
        cursor: disabled ? 'not-allowed' : 'pointer',
        opacity: disabled ? 0.4 : 1,
        transform: isPressed && !disabled ? 'scale(0.96)' : 'scale(1)',
        transition: 'background var(--duration-micro) var(--ease-out), color var(--duration-micro) var(--ease-out), transform var(--duration-micro)',
        outline: 'none',
        padding: 0,
        ...sizeStyles[size],
        ...getVariantStyle(),
        ...style,
      }}
      onMouseEnter={() => setIsHovered(true)}
      onMouseLeave={() => { setIsHovered(false); setIsPressed(false); }}
      onMouseDown={() => setIsPressed(true)}
      onMouseUp={() => setIsPressed(false)}
      onFocus={(e) => { e.currentTarget.style.boxShadow = 'var(--color-focus-ring)'; }}
      onBlur={(e) => { e.currentTarget.style.boxShadow = 'none'; }}
    >
      {icon}
    </button>
  );
};
