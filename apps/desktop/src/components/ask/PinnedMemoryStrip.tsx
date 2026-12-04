import React, { useState } from 'react';
import { Pin, X } from 'lucide-react';
import { ClipboardItem } from '../../types';

interface PinnedMemoryStripProps {
  memories: ClipboardItem[];
  onUnpin: (id: string) => void;
}

export const PinnedMemoryStrip: React.FC<PinnedMemoryStripProps> = ({ memories, onUnpin }) => {
  const [expanded, setExpanded] = useState(false);
  if (memories.length === 0) return null;

  return (
    <div
      style={{
        marginBottom: '14px',
        borderRadius: 'var(--radius-lg)',
        border: '1px solid var(--color-hairline)',
        background: 'var(--color-surface)',
        boxShadow: 'var(--shadow-raised)',
        padding: '10px 16px',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px' }}>
        <button
          type="button"
          onClick={() => setExpanded((v) => !v)}
          style={{
            display: 'inline-flex',
            alignItems: 'center',
            gap: '6px',
            background: 'transparent',
            border: 'none',
            padding: 0,
            color: 'var(--color-text)',
            fontSize: 'var(--text-xs)',
            fontWeight: 500,
            cursor: 'pointer',
          }}
        >
          <Pin size={12} color="var(--color-success)" />
          <span>{memories.length} pinned {memories.length === 1 ? 'note' : 'notes'}</span>
        </button>
        <span style={{ fontSize: '11px', color: 'var(--color-secondary)' }}>
          {expanded ? 'Click to collapse' : 'Included in answers'}
        </span>
      </div>

      {expanded && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: '6px', marginTop: '10px' }}>
          {memories.map((m) => (
            <div
              key={m.id}
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                gap: '8px',
                padding: '7px 12px',
                borderRadius: 'var(--radius-sm)',
                background: 'var(--color-canvas)',
                fontSize: '12px',
                color: 'var(--color-text)',
              }}
            >
              <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                {m.sourceApp ? `${m.sourceApp}: ` : ''}
                {m.content}
              </span>
              <button
                type="button"
                aria-label="Unpin context"
                onClick={() => onUnpin(m.id)}
                style={{
                  background: 'transparent',
                  border: 'none',
                  color: 'var(--color-secondary)',
                  cursor: 'pointer',
                  padding: '2px',
                  display: 'inline-flex',
                }}
              >
                <X size={12} />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
