import React, { useState } from 'react';

export interface ListRowProps {
  title: React.ReactNode;
  subtitle?: React.ReactNode;
  leftIcon?: React.ReactNode;
  rightContent?: React.ReactNode;
  isSelected?: boolean;
  isHoverable?: boolean;
  height?: number | string;
  onClick?: () => void;
  ariaLabel?: string;
}

export const ListRow: React.FC<ListRowProps> = ({
  title,
  subtitle,
  leftIcon,
  rightContent,
  isSelected = false,
  isHoverable = true,
  height = '44px',
  onClick,
  ariaLabel,
}) => {
  const [isHovered, setIsHovered] = useState(false);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if ((e.key === 'Enter' || e.key === ' ') && onClick) {
      e.preventDefault();
      onClick();
    }
  };

  const getBackground = () => {
    if (isSelected) return 'var(--color-panel)';
    if (isHoverable && isHovered) return 'var(--color-surface-hover)';
    return 'transparent';
  };

  return (
    <div
      role={onClick ? 'button' : undefined}
      tabIndex={onClick ? 0 : undefined}
      aria-label={ariaLabel}
      aria-selected={onClick ? isSelected : undefined}
      onClick={onClick}
      onKeyDown={handleKeyDown}
      onMouseEnter={() => setIsHovered(true)}
      onMouseLeave={() => setIsHovered(false)}
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
        height,
        padding: '0 12px',
        borderRadius: 'var(--radius-sm)',
        background: getBackground(),
        cursor: onClick ? 'pointer' : 'default',
        outline: 'none',
        userSelect: 'none',
        transition: 'background var(--duration-micro) var(--ease-out)',
        borderBottom: '1px solid var(--color-hairline)',
        boxSizing: 'border-box',
      }}
      onFocus={(e) => { if (onClick) e.currentTarget.style.boxShadow = 'var(--color-focus-ring)'; }}
      onBlur={(e) => { if (onClick) e.currentTarget.style.boxShadow = 'none'; }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: '10px', overflow: 'hidden', flex: 1, minWidth: 0 }}>
        {leftIcon && <div style={{ flexShrink: 0, display: 'flex', alignItems: 'center', color: 'var(--color-secondary)' }}>{leftIcon}</div>}
        <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, overflow: 'hidden' }}>
          <div style={{ fontSize: 'var(--text-sm)', color: 'var(--color-text)', fontWeight: 'var(--font-medium)', textOverflow: 'ellipsis', overflow: 'hidden', whiteSpace: 'nowrap' }}>
            {title}
          </div>
          {subtitle && (
            <div style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', textOverflow: 'ellipsis', overflow: 'hidden', whiteSpace: 'nowrap' }}>
              {subtitle}
            </div>
          )}
        </div>
      </div>
      {rightContent && (
        <div style={{ flexShrink: 0, marginLeft: '12px', display: 'flex', alignItems: 'center', fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
          {rightContent}
        </div>
      )}
    </div>
  );
};
