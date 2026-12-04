import React from 'react';

export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'destructive-ghost';
export type ButtonSize = 'sm' | 'md' | 'lg';

export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  isLoading?: boolean;
  leftIcon?: React.ReactNode;
  rightIcon?: React.ReactNode;
}

const variantStyles: Record<ButtonVariant, React.CSSProperties> = {
  primary: {
    background: '#111317',
    color: '#FFFFFF',
    border: '1px solid #111317',
    fontWeight: 'var(--font-medium)',
    boxShadow: '0 4px 14px rgba(17, 19, 23, 0.12)',
  },
  secondary: {
    background: 'var(--color-surface)',
    color: 'var(--color-text)',
    border: '1px solid var(--color-hairline)',
    fontWeight: 'var(--font-medium)',
    boxShadow: '0 2px 8px rgba(17, 19, 23, 0.03)',
  },
  ghost: {
    background: 'transparent',
    color: 'var(--color-secondary)',
    border: '1px solid transparent',
    fontWeight: 'var(--font-medium)',
  },
  'destructive-ghost': {
    background: 'transparent',
    color: 'var(--color-danger)',
    border: '1px solid transparent',
    fontWeight: 'var(--font-medium)',
  },
};

const sizeStyles: Record<ButtonSize, React.CSSProperties> = {
  sm: {
    padding: '5px 14px',
    fontSize: 'var(--text-xs)',
    borderRadius: 'var(--radius-full)',
    height: '32px',
  },
  md: {
    padding: '7px 18px',
    fontSize: 'var(--text-sm)',
    borderRadius: 'var(--radius-full)',
    height: '38px',
  },
  lg: {
    padding: '10px 22px',
    fontSize: 'var(--text-base)',
    borderRadius: 'var(--radius-full)',
    height: '44px',
  },
};

export const Button: React.FC<ButtonProps> = ({
  variant = 'secondary',
  size = 'md',
  isLoading = false,
  leftIcon,
  rightIcon,
  disabled,
  children,
  style,
  ...props
}) => {
  const [isHovered, setIsHovered] = React.useState(false);
  const [isPressed, setIsPressed] = React.useState(false);

  const baseStyle: React.CSSProperties = {
    display: 'inline-flex',
    alignItems: 'center',
    justifyContent: 'center',
    gap: '6px',
    fontFamily: 'var(--font-sans)',
    cursor: disabled || isLoading ? 'not-allowed' : 'pointer',
    opacity: disabled ? 0.52 : 1,
    transform: isPressed && !disabled && !isLoading ? 'scale(0.98)' : 'none',
    transition: 'background var(--duration-micro) var(--ease-out), box-shadow var(--duration-micro) var(--ease-out), opacity var(--duration-micro)',
    outline: 'none',
    whiteSpace: 'nowrap',
    userSelect: 'none',
    ...sizeStyles[size],
    ...variantStyles[variant],
    ...(isHovered && !disabled && !isLoading ? getHoverStyle(variant) : {}),
    ...style,
  };

  const mergedClassName = [variant === 'primary' ? 'nodra-btn-luminous' : '', props.className || '']
    .filter(Boolean)
    .join(' ');

  return (
    <button
      {...props}
      className={mergedClassName || undefined}
      disabled={disabled || isLoading}
      style={baseStyle}
      onMouseEnter={() => setIsHovered(true)}
      onMouseLeave={() => { setIsHovered(false); setIsPressed(false); }}
      onMouseDown={() => setIsPressed(true)}
      onMouseUp={() => setIsPressed(false)}
    >
      {isLoading ? <Spinner size={size} /> : leftIcon}
      {children}
      {!isLoading && rightIcon}
    </button>
  );
};

function getHoverStyle(variant: ButtonVariant): React.CSSProperties {
  switch (variant) {
    case 'primary':
      return { background: '#232730', borderColor: '#232730' };
    case 'secondary':
      return { background: 'var(--color-surface-hover)', borderColor: 'var(--color-hairline-highlight)' };
    case 'ghost':
      return { background: 'var(--color-panel)', color: 'var(--color-text)' };
    case 'destructive-ghost':
      return { background: 'var(--color-danger-subtle)' };
  }
}

const Spinner: React.FC<{ size: ButtonSize }> = ({ size }) => {
  const dim = size === 'sm' ? 12 : size === 'md' ? 14 : 16;
  return (
    <svg width={dim} height={dim} viewBox="0 0 16 16" fill="none" style={{ animation: 'spin 0.8s linear infinite' }}>
      <circle cx="8" cy="8" r="6" stroke="currentColor" strokeWidth="2" strokeOpacity="0.25" />
      <path d="M14 8a6 6 0 00-6-6" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
    </svg>
  );
};
