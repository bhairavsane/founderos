import React from 'react';

export interface KbdProps extends React.HTMLAttributes<HTMLElement> {
  children: React.ReactNode;
}

export const Kbd: React.FC<KbdProps> = ({ children, style, ...props }) => (
  <kbd
    {...props}
    style={{
      display: 'inline-flex',
      alignItems: 'center',
      justifyContent: 'center',
      padding: '2px 6px',
      fontSize: '11px',
      fontFamily: 'var(--font-mono)',
      fontWeight: 'var(--font-medium)',
      color: 'var(--color-secondary)',
      background: 'var(--color-hairline)',
      border: '1px solid var(--color-hairline-highlight)',
      borderRadius: '4px',
      lineHeight: 1,
      userSelect: 'none',
      ...style,
    }}
  >
    {children}
  </kbd>
);
