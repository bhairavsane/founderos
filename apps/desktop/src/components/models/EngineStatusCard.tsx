import React from 'react';
import { Card } from '../ui/Card';

export type EngineStatus = 'Ready' | 'Setup needed' | 'Text search only';

export interface EngineStatusCardProps {
  category: string;
  modelName: string;
  status: EngineStatus;
  description: string;
  action?: React.ReactNode;
}

export const EngineStatusCard: React.FC<EngineStatusCardProps> = ({
  category,
  modelName,
  status,
  description,
  action,
}) => {
  const isReady = status === 'Ready';

  return (
    <Card
      variant="surface"
      style={{
        padding: '24px',
        display: 'flex',
        flexDirection: 'column',
        justifyContent: 'space-between',
        background: 'var(--color-surface)',
      }}
    >
      <div>
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            marginBottom: '12px',
          }}
        >
          <span style={{ fontSize: '12px', fontWeight: 500, color: 'var(--color-secondary)' }}>{category}</span>
          <span
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: '6px',
              padding: '3px 10px',
              borderRadius: 'var(--radius-full)',
              background: isReady ? 'var(--color-success-subtle)' : 'var(--color-warning-subtle)',
              color: isReady ? 'var(--color-success)' : 'var(--color-warning)',
              fontSize: '11.5px',
              fontWeight: 500,
            }}
          >
            <span
              style={{
                width: '6px',
                height: '6px',
                borderRadius: '50%',
                background: isReady ? 'var(--color-success-dot)' : 'var(--color-warning)',
              }}
            />
            {status}
          </span>
        </div>

        <div style={{ fontSize: '24px', fontWeight: 300, color: 'var(--color-text)', letterSpacing: '-0.02em', marginBottom: '8px' }}>
          {modelName}
        </div>

        <p style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', lineHeight: 1.5, margin: 0, marginBottom: '16px' }}>
          {description}
        </p>
      </div>

      {action && (
        <div style={{ paddingTop: '14px', borderTop: '1px solid var(--color-hairline)', display: 'flex', justifyContent: 'flex-start' }}>
          {action}
        </div>
      )}
    </Card>
  );
};
