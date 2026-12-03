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
        bottom: '46px',
        width: '288px',
        background: 'rgba(255, 255, 255, 0.94)',
        backdropFilter: 'blur(24px)',
        border: '1px solid rgba(17, 19, 23, 0.08)',
        borderRadius: '22px',
        boxShadow: '0 24px 50px -12px rgba(17, 19, 23, 0.16)',
        padding: '10px',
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
          padding: '4px 10px 8px',
          borderBottom: '1px solid rgba(17, 19, 23, 0.06)',
          marginBottom: '2px',
        }}
      >
        <span style={{ fontSize: '11.5px', fontWeight: 500, color: '#4B525E', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
          Actions · {item.fileName}
        </span>
        <button
          type="button"
          onClick={onClose}
          style={{
            background: '#F3F4F2',
            border: 'none',
            borderRadius: '999px',
            color: '#4B525E',
            fontSize: '10px',
            cursor: 'pointer',
            padding: '2px 8px',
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
              padding: '8px 12px',
              borderRadius: '14px',
              border: 'none',
              background: isFocused ? '#111317' : 'transparent',
              color: isFocused ? '#FFFFFF' : '#111317',
              fontSize: '12px',
              cursor: 'pointer',
              textAlign: 'left',
            }}
          >
            <span style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
              <kbd
                style={{
                  fontSize: '10px',
                  padding: '2px 6px',
                  borderRadius: '999px',
                  background: isFocused ? 'rgba(255,255,255,0.2)' : '#F3F4F2',
                  color: isFocused ? '#FFFFFF' : '#4B525E',
                }}
              >
                {action.shortcut}
              </kbd>
              <span style={{ fontWeight: 500 }}>{action.label}</span>
            </span>
            <span style={{ fontSize: '10.5px', opacity: 0.7 }}>{action.hint}</span>
          </button>
        );
      })}
    </div>
  );
};
