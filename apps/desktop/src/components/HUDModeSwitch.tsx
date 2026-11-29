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
    className="hud-corner-fade-border"
    style={{
      position: 'relative',
      display: 'inline-flex',
      alignItems: 'center',
      gap: '2px',
      padding: '3px',
      borderRadius: '10px',
      background: 'rgba(255, 255, 255, 0.04)',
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
          className={active ? 'hud-corner-fade-border' : undefined}
          onClick={() => onChangeMode(m.id)}
          style={{
            position: 'relative',
            height: '26px',
            padding: '0 11px',
            borderRadius: '7px',
            border: 'none',
            background: active ? 'rgba(255, 255, 255, 0.13)' : 'transparent',
            color: active ? '#ffffff' : '#cbd5e1',
            fontSize: '12px',
            fontWeight: active ? 600 : 500,
            cursor: 'pointer',
            lineHeight: 1,
          }}
        >
          {m.label}
        </button>
      );
    })}
  </div>
);
