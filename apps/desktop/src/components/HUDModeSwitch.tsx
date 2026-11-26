import React from 'react';
import { SearchResultItem } from '../types.ts';
import { HUDMode } from '../utils/hudKeyState';

interface HUDModeSwitchProps {
  mode: HUDMode;
  onChangeMode: (mode: HUDMode) => void;
  pinnedHit: SearchResultItem | null;
  onClearPin: () => void;
}

const MODES: Array<{ id: HUDMode; label: string; tag?: string }> = [
  { id: 'search', label: 'Search' },
  { id: 'ask', label: 'Ask' },
  { id: 'clipboard', label: 'Clipboard' },
];

export const HUDModeSwitch: React.FC<HUDModeSwitchProps> = ({
  mode,
  onChangeMode,
  pinnedHit,
  onClearPin,
}) => (
  <div
    style={{
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'space-between',
      gap: '10px',
      padding: '8px 16px',
      borderBottom: '1px solid var(--border)',
      background: 'rgba(15, 23, 42, 0.5)',
    }}
  >
    <div role="tablist" aria-label="HUD mode switch" style={{ display: 'flex', gap: '6px' }}>
      {MODES.map((m) => {
        const active = mode === m.id;
        return (
          <button
            key={m.id}
            type="button"
            role="tab"
            aria-selected={active}
            onClick={() => onChangeMode(m.id)}
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: '5px',
              padding: '4px 10px',
              borderRadius: '6px',
              border: active ? '1px solid rgba(96, 165, 250, 0.4)' : '1px solid transparent',
              background: active ? 'rgba(37, 99, 235, 0.25)' : 'transparent',
              color: active ? '#e2e8f0' : '#94a3b8',
              fontSize: '12px',
              fontWeight: active ? 600 : 500,
              cursor: 'pointer',
            }}
          >
            <span>{m.label}</span>
            {m.tag && (
              <span style={{ fontSize: '9px', textTransform: 'uppercase', opacity: 0.7, background: '#1e293b', padding: '1px 4px', borderRadius: '3px' }}>
                {m.tag}
              </span>
            )}
          </button>
        );
      })}
    </div>

    {pinnedHit && (
      <div
        style={{
          display: 'inline-flex',
          alignItems: 'center',
          gap: '6px',
          maxWidth: '280px',
          padding: '3px 8px',
          borderRadius: '999px',
          background: 'rgba(37, 99, 235, 0.2)',
          border: '1px solid rgba(96, 165, 250, 0.35)',
          color: '#bfdbfe',
          fontSize: '11px',
        }}
      >
        <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
          Pinned: {pinnedHit.fileName}{pinnedHit.timestampOrPage ? ` (${pinnedHit.timestampOrPage})` : ''}
        </span>
        <button
          type="button"
          aria-label="Clear pinned context"
          onClick={onClearPin}
          style={{
            background: 'transparent',
            border: 'none',
            color: '#93c5fd',
            cursor: 'pointer',
            padding: 0,
            fontSize: '12px',
            lineHeight: 1,
          }}
        >
          ×
        </button>
      </div>
    )}
  </div>
);
