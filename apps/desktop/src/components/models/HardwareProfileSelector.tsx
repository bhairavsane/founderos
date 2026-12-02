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
    name: 'Battery Saver',
    desc: 'Lightest background footprint. Great when working unplugged on a laptop.',
  },
  {
    id: 'standard',
    name: 'Balanced',
    desc: 'Smooth everyday speed and quiet background indexing. Recommended for most computers.',
  },
  {
    id: 'performance',
    name: 'Fastest',
    desc: 'Uses more CPU/GPU power for rapid folder indexing and faster long answers.',
  },
];

export const HardwareProfileSelector: React.FC<HardwareProfileSelectorProps> = ({
  profile,
  onChange,
}) => {
  return (
    <Card variant="surface" style={{ padding: '24px' }}>
      <div style={{ marginBottom: '16px' }}>
        <h3 style={{ fontSize: '18px', fontWeight: 'var(--font-medium)', color: 'var(--color-text)', marginBottom: '4px' }}>
          Performance mode
        </h3>
        <p style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
          Choose how much computer power Nodra uses in the background.
        </p>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: '12px' }}>
        {PROFILES.map((p) => {
          const isSelected = profile === p.id;
          return (
            <div
              key={p.id}
              onClick={() => onChange(p.id)}
              style={{
                padding: '16px 18px',
                borderRadius: 'var(--radius-lg)',
                background: isSelected ? 'var(--card-tint-olive)' : 'var(--color-canvas)',
                border: isSelected ? '1px solid var(--color-hairline-highlight)' : '1px solid var(--color-hairline)',
                cursor: 'pointer',
                display: 'flex',
                flexDirection: 'column',
                gap: '6px',
                transition: 'background var(--duration-micro), border-color var(--duration-micro)',
              }}
            >
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
                <span style={{ fontSize: 'var(--text-sm)', fontWeight: 'var(--font-medium)', color: 'var(--color-text)' }}>
                  {p.name}
                </span>
                {isSelected && (
                  <span style={{ width: '8px', height: '8px', borderRadius: 'var(--radius-full)', background: '#111317' }} />
                )}
              </div>
              <p style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', lineHeight: 1.45, margin: 0 }}>
                {p.desc}
              </p>
            </div>
          );
        })}
      </div>
    </Card>
  );
};
