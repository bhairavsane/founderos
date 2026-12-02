import React from 'react';
import { Card } from '../ui/Card';

export type HardwareProfile = 'lite' | 'standard' | 'performance';

export interface HardwareProfileSelectorProps {
  profile: HardwareProfile;
  onChange: (profile: HardwareProfile) => void;
}

const PROFILES: { id: HardwareProfile; name: string; desc: string }[] = [
  {
    id: 'lite',
    name: 'Lite',
    desc: 'Lowest background resource usage. Prioritizes low memory consumption for laptops on battery.',
  },
  {
    id: 'standard',
    name: 'Standard',
    desc: 'Balanced concurrency and response latency. Recommended for everyday desktop productivity.',
  },
  {
    id: 'performance',
    name: 'Performance',
    desc: 'Maximum generation throughput with multi-threaded chat evaluation and fast batch indexing.',
  },
];

export const HardwareProfileSelector: React.FC<HardwareProfileSelectorProps> = ({
  profile,
  onChange,
}) => {
  return (
    <Card variant="panel" style={{ padding: 'var(--space-5)' }}>
      <div style={{ marginBottom: 'var(--space-4)' }}>
        <h3
          style={{
            fontSize: 'var(--text-base)',
            fontWeight: 'var(--font-medium)',
            color: 'var(--color-text)',
            marginBottom: 'var(--space-1)',
          }}
        >
          Hardware profile
        </h3>
        <p style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
          Adjusts runtime concurrency and batch sizes. Indexing schema and embedding data remain identical.
        </p>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: '10px' }}>
        {PROFILES.map((p) => {
          const isSelected = profile === p.id;
          return (
            <div
              key={p.id}
              onClick={() => onChange(p.id)}
              style={{
                padding: '12px',
                borderRadius: 'var(--radius-sm)',
                background: isSelected ? 'var(--color-surface)' : 'rgba(255, 255, 255, 0.01)',
                border: isSelected ? '1px solid var(--color-hairline-highlight)' : '1px solid var(--color-hairline)',
                cursor: 'pointer',
                display: 'flex',
                flexDirection: 'column',
                gap: '6px',
                transition: 'background var(--duration-micro), border-color var(--duration-micro)',
              }}
            >
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
                <span style={{ fontSize: 'var(--text-sm)', fontWeight: 'var(--font-medium)', color: isSelected ? 'var(--color-text)' : 'var(--color-secondary)' }}>
                  {p.name}
                </span>
                {isSelected && (
                  <span
                    style={{
                      width: '6px',
                      height: '6px',
                      borderRadius: 'var(--radius-full)',
                      background: 'var(--color-accent)',
                    }}
                  />
                )}
              </div>
              <p style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', lineHeight: 1.4, margin: 0 }}>
                {p.desc}
              </p>
            </div>
          );
        })}
      </div>
    </Card>
  );
};
