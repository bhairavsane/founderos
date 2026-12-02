import React from 'react';
import { SearchResultItem } from '../types.ts';
import { HUDActionDescriptor, HUDActionId, getHUDActions } from '../utils/hudActions';

interface HUDActionDrawerProps {
  open: boolean;
  item: SearchResultItem | null;
  activeIndex: number;
  onSelectIndex: (index: number) => void;
  onExecute: (actionId: HUDActionId) => void;
  onClose: () => void;
}

export const HUDActionDrawer: React.FC<HUDActionDrawerProps> = ({
  open,
  item,
  activeIndex,
  onSelectIndex,
  onExecute,
  onClose,
}) => {
  if (!open || !item) return null;
  const actions: HUDActionDescriptor[] = getHUDActions(item);
  if (actions.length === 0) return null;

  return (
    <div
      role="menu"
      aria-label="Quick actions drawer"
      style={{
        position: 'absolute',
        right: '16px',
        bottom: '44px',
        width: '280px',
        background: 'rgba(15, 18, 28, 0.94)',
        backdropFilter: 'blur(16px)',
        border: '1px solid rgba(255, 255, 255, 0.16)',
        borderRadius: '12px',
        boxShadow: '0 20px 40px rgba(0, 0, 0, 0.65)',
        padding: '8px',
        zIndex: 40,
        display: 'flex',
        flexDirection: 'column',
        gap: '4px',
      }}
    >
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          padding: '4px 8px 6px',
          borderBottom: '1px solid rgba(255, 255, 255, 0.1)',
          marginBottom: '2px',
        }}
      >
        <span style={{ fontSize: '11px', fontWeight: 600, color: '#cbd5e1', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
          Actions · {item.fileName}
        </span>
        <button
          type="button"
          onClick={onClose}
          style={{
            background: 'transparent',
            border: 'none',
            color: '#cbd5e1',
            fontSize: '10px',
            cursor: 'pointer',
            padding: '2px 4px',
          }}
        >
          Esc
        </button>
      </div>

      {actions.map((action, idx) => {
        const isFocused = idx === activeIndex;
        return (
          <button
            key={action.id}
            type="button"
            role="menuitem"
            aria-selected={isFocused}
            onMouseEnter={() => onSelectIndex(idx)}
            onClick={() => onExecute(action.id)}
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              gap: '8px',
              width: '100%',
              padding: '7px 10px',
              borderRadius: '8px',
              border: 'none',
              background: isFocused ? '#1e40af' : 'transparent',
              color: isFocused ? '#ffffff' : '#f8fafc',
              fontSize: '12px',
              cursor: 'pointer',
              textAlign: 'left',
            }}
          >
            <span style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
              <kbd
                style={{
                  fontSize: '10px',
                  padding: '1px 5px',
                  borderRadius: '4px',
                  background: isFocused ? 'rgba(255,255,255,0.2)' : '#1e293b',
                  color: isFocused ? '#ffffff' : '#94a3b8',
                }}
              >
                {action.shortcut}
              </kbd>
              <span style={{ fontWeight: 500 }}>{action.label}</span>
            </span>
            <span style={{ fontSize: '10px', opacity: 0.7 }}>{action.hint}</span>
          </button>
        );
      })}
    </div>
  );
};
