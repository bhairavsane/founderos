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
      padding: '3px 8px',
      fontSize: '11px',
      fontFamily: 'var(--font-sans)',
      fontWeight: 'var(--font-medium)',
      color: 'var(--color-secondary)',
      background: 'var(--color-panel)',
      border: '1px solid var(--color-hairline)',
      borderRadius: 'var(--radius-full)',
      lineHeight: 1.1,
      userSelect: 'none',
      ...style,
    }}
  >
    {children}
  </kbd>
);
