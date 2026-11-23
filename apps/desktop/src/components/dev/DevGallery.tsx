import React, { useState } from 'react';
import { SegmentedControl, Button } from '../ui';
import { DevPrimitivesSection } from './DevPrimitivesSection';
import { DevFixturesSection } from './DevFixturesSection';

interface DevGalleryProps {
  onBack?: () => void;
  initialTab?: 'primitives' | 'fixtures';
}

export const DevGallery: React.FC<DevGalleryProps> = ({ onBack, initialTab = 'primitives' }) => {
  const [activeTab, setActiveTab] = useState<'primitives' | 'fixtures'>(initialTab);

  return (
    <div
      style={{
        padding: '32px',
        maxWidth: '1100px',
        margin: '0 auto',
        display: 'flex',
        flexDirection: 'column',
        gap: '24px',
        fontFamily: 'var(--font-sans)',
      }}
    >
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', borderBottom: '1px solid var(--color-hairline)', paddingBottom: '16px' }}>
        <div>
          <h1 style={{ margin: 0, fontSize: 'var(--text-xl)', fontWeight: 'var(--font-semibold)', color: 'var(--color-text)' }}>
            Component gallery
          </h1>
          <p style={{ margin: '4px 0 0', fontSize: 'var(--text-sm)', color: 'var(--color-secondary)' }}>
            Isolated component preview and interactive state verification harness.
          </p>
        </div>
        <div style={{ display: 'flex', gap: '12px', alignItems: 'center' }}>
          <SegmentedControl
            options={[
              { value: 'primitives', label: 'Primitives (19)' },
              { value: 'fixtures', label: 'Screen fixtures' },
            ]}
            value={activeTab}
            onChange={(val) => setActiveTab(val as typeof activeTab)}
          />
          {onBack && (
            <Button variant="secondary" size="sm" onClick={onBack}>
              Back to app
            </Button>
          )}
        </div>
      </div>

      {activeTab === 'primitives' ? <DevPrimitivesSection /> : <DevFixturesSection />}
    </div>
  );
};

export default DevGallery;
