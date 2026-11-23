import React from 'react';
import { Chip } from '../ui';

export interface DragDropOverlayProps {
  isVisible: boolean;
}

export const DragDropOverlay: React.FC<DragDropOverlayProps> = ({ isVisible }) => {
  if (!isVisible) return null;

  return (
    <div
      style={{
        position: 'absolute',
        inset: 0,
        background: 'rgba(0, 0, 0, 0.7)',
        border: '2px dashed var(--color-secondary)',
        borderRadius: 'var(--radius-md)',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        zIndex: 50,
        pointerEvents: 'none',
      }}
    >
      <Chip variant="default" style={{ fontSize: '13px', padding: '8px 16px', background: 'var(--color-panel)' }}>
        Drop folder to index into FounderOS
      </Chip>
    </div>
  );
};
