import React from 'react';
import { HUDMode } from '../utils/hudKeyState';

interface HUDModeSwitchProps {
  mode: HUDMode;
  onChangeMode: (mode: HUDMode) => void;
}

const MODES: Array<{ id: HUDMode; label: string }> = [
  { id: 'search', label: 'Search' },
  { id: 'ask', label: 'Ask' },
  { id: 'clipboard', label: 'Clipboard' },
];

export const HUDModeSwitch: React.FC<HUDModeSwitchProps> = ({ mode, onChangeMode }) => (
  <div
    role="tablist"
    aria-label="HUD mode switch"
    style={{
      display: 'inline-flex',
      alignItems: 'center',
      padding: '3px',
      borderRadius: '999px',
      background: 'rgba(17, 19, 23, 0.05)',
      gap: '2px',
      flexShrink: 0,
    }}
  >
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
            position: 'relative',
            height: '28px',
            padding: '0 13px',
            borderRadius: '999px',
            border: 'none',
            background: active ? '#111317' : 'transparent',
            boxShadow: active ? '0 2px 8px rgba(17, 19, 23, 0.14)' : 'none',
            color: active ? '#FFFFFF' : '#5A606D',
            fontSize: '12px',
            fontWeight: active ? 500 : 400,
            cursor: 'pointer',
            display: 'inline-flex',
            alignItems: 'center',
            lineHeight: 1,
            transition: 'background 140ms ease, color 140ms ease',
          }}
        >
          <span>{m.label}</span>
        </button>
      );
    })}
  </div>
);
