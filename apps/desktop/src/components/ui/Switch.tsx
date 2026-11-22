import React from 'react';

export interface SwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  'aria-label'?: string;
}

export const Switch: React.FC<SwitchProps> = ({
  checked,
  onChange,
  disabled = false,
  'aria-label': ariaLabel,
}) => (
  <button
    type="button"
    role="switch"
    aria-checked={checked}
    aria-label={ariaLabel}
    disabled={disabled}
    onClick={() => !disabled && onChange(!checked)}
    style={{
      width: '36px',
      height: '20px',
      borderRadius: 'var(--radius-full)',
      background: checked ? 'var(--color-accent)' : 'var(--color-hairline-highlight)',
      border: 'none',
      cursor: disabled ? 'not-allowed' : 'pointer',
      position: 'relative',
      padding: '2px',
      outline: 'none',
      opacity: disabled ? 0.4 : 1,
      transition: 'background var(--duration-ui) var(--ease-out)',
    }}
    onFocus={(e) => { e.currentTarget.style.boxShadow = 'var(--color-focus-ring)'; }}
    onBlur={(e) => { e.currentTarget.style.boxShadow = 'none'; }}
  >
    <div
      style={{
        width: '16px',
        height: '16px',
        borderRadius: 'var(--radius-full)',
        background: '#ffffff',
        transform: checked ? 'translateX(16px)' : 'translateX(0)',
        transition: 'transform var(--duration-ui) var(--ease-out)',
        boxShadow: '0 1px 3px rgba(0, 0, 0, 0.3)',
      }}
    />
  </button>
);
