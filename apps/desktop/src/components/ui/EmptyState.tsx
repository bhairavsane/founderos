import React from 'react';

export interface EmptyStateProps {
  icon?: React.ReactNode;
  title: string;
  description?: string;
  action?: React.ReactNode;
}

export const EmptyState: React.FC<EmptyStateProps> = ({
  icon,
  title,
  description,
  action,
}) => (
  <div
    style={{
      display: 'flex',
      flexDirection: 'column',
      alignItems: 'center',
      justifyContent: 'center',
      padding: 'var(--space-10) var(--space-6)',
      textAlign: 'center',
      maxWidth: '440px',
      margin: '0 auto',
      gap: 'var(--space-3)',
    }}
  >
    {icon && (
      <div
        style={{
          color: 'var(--color-secondary)',
          background: 'var(--color-surface)',
          border: '1px solid var(--color-hairline)',
          borderRadius: 'var(--radius-lg)',
          padding: '16px',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          marginBottom: 'var(--space-2)',
        }}
      >
        {icon}
      </div>
    )}
    <h3
      style={{
        fontSize: 'var(--text-md)',
        fontWeight: 'var(--font-semibold)',
        color: 'var(--color-text)',
      }}
    >
      {title}
    </h3>
    {description && (
      <p
        style={{
          fontSize: 'var(--text-sm)',
          color: 'var(--color-secondary)',
          lineHeight: 1.5,
        }}
      >
        {description}
      </p>
    )}
    {action && (
      <div style={{ marginTop: 'var(--space-2)' }}>
        {action}
      </div>
    )}
  </div>
);
