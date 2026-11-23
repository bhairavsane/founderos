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
    <Card variant="panel" style={{ padding: 'var(--space-5)', display: 'flex', flexDirection: 'column', justifyContent: 'space-between' }}>
      <div>
        <div
          style={{
            fontSize: '11px',
            fontWeight: 'var(--font-medium)',
            textTransform: 'uppercase',
            letterSpacing: '0.05em',
            color: 'var(--color-secondary)',
            marginBottom: 'var(--space-2)',
          }}
        >
          {category}
        </div>

        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 'var(--space-2)' }}>
          <span style={{ fontSize: 'var(--text-lg)', fontWeight: 'var(--font-semibold)', color: 'var(--color-text)' }}>
            {modelName}
          </span>
          <div style={{ display: 'flex', alignItems: 'center', gap: '6px', fontSize: 'var(--text-xs)', color: isReady ? 'var(--color-success)' : 'var(--color-secondary)' }}>
            <span
              style={{
                width: '6px',
                height: '6px',
                borderRadius: 'var(--radius-full)',
                background: isReady ? 'var(--color-success)' : 'var(--color-secondary)',
                display: 'inline-block',
              }}
            />
            <span>{status}</span>
          </div>
        </div>

        <p style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', lineHeight: 1.5, margin: 0, marginBottom: 'var(--space-4)' }}>
          {description}
        </p>
      </div>

      {action && (
        <div style={{ paddingTop: 'var(--space-3)', borderTop: '1px solid var(--color-hairline)', display: 'flex', justifyContent: 'flex-start' }}>
          {action}
        </div>
      )}
    </Card>
  );
};
