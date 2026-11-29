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
      gap: '6px',
      flexShrink: 0,
    }}
  >
    {MODES.map((m, idx) => {
      const active = mode === m.id;
      const prevActive = idx > 0 && mode === MODES[idx - 1].id;
      return (
        <React.Fragment key={m.id}>
          {idx > 0 && !active && !prevActive && (
            <span
              aria-hidden="true"
              style={{
                width: '1px',
                height: '15px',
                background: 'rgba(255, 255, 255, 0.14)',
              }}
            />
          )}
          <button
            type="button"
            role="tab"
            aria-selected={active}
            className={active ? 'hud-corner-fade-border' : undefined}
            onClick={() => onChangeMode(m.id)}
            style={{
              position: 'relative',
              height: '32px',
              padding: active ? '0 14px' : '0 10px',
              borderRadius: '999px',
              border: 'none',
              background: active
                ? 'radial-gradient(ellipse at 50% 100%, rgba(59, 130, 246, 0.32), rgba(255, 255, 255, 0.08))'
                : 'transparent',
              boxShadow: active ? '0 2px 12px rgba(59, 130, 246, 0.22)' : 'none',
              color: active ? '#ffffff' : '#94a3b8',
              fontSize: '12.5px',
              fontWeight: active ? 600 : 500,
              cursor: 'pointer',
              display: 'inline-flex',
              alignItems: 'center',
              gap: '6px',
              lineHeight: 1,
            }}
          >
            <span>{m.label}</span>
            {active && (
              <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" style={{ opacity: 0.85 }}>
                <polyline points="9 10 4 15 9 20" />
                <path d="M20 4v7a4 4 0 0 1-4 4H4" />
              </svg>
            )}
          </button>
        </React.Fragment>
      );
    })}
  </div>
);
