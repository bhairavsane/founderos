import React from 'react';
import { Home as HomeIcon, Search, MessageSquare, Folder, Cpu, PanelLeftClose, PanelLeft, LucideIcon } from 'lucide-react';
import { FounderOSMark } from './Icons';
import { NavTab } from '../types';
import { Tooltip } from './ui';

export interface SidebarProps {
  currentTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  isCollapsed: boolean;
  onToggleCollapse: () => void;
  footerSlot?: React.ReactNode;
  hoverTab?: NavTab | null;
  focusTab?: NavTab | null;
  tooltipTab?: NavTab | null;
}

interface NavItemDef {
  tab: NavTab;
  label: string;
  icon: LucideIcon;
}

const navItems: NavItemDef[] = [
  { tab: 'home', label: 'Home', icon: HomeIcon },
  { tab: 'search', label: 'Universal search', icon: Search },
  { tab: 'ask', label: 'Ask FounderOS', icon: MessageSquare },
  { tab: 'library', label: 'Library', icon: Folder },
  { tab: 'models', label: 'Models and settings', icon: Cpu },
];

export const Sidebar: React.FC<SidebarProps> = ({
  currentTab,
  onSelectTab,
  isCollapsed,
  onToggleCollapse,
  footerSlot,
  hoverTab,
  focusTab,
  tooltipTab,
}) => {
  return (
    <aside
      aria-label="Main navigation"
      style={{
        width: isCollapsed ? 'var(--shell-sidebar-collapsed)' : 'var(--shell-sidebar-width)',
        minWidth: isCollapsed ? 'var(--shell-sidebar-collapsed)' : 'var(--shell-sidebar-width)',
        height: '100%',
        background: 'var(--color-surface)',
        borderRight: '1px solid var(--color-hairline)',
        display: 'flex',
        flexDirection: 'column',
        justifyContent: 'space-between',
        padding: isCollapsed ? '12px 8px' : '16px 12px',
        transition: 'width var(--duration-ui) var(--ease-out), padding var(--duration-ui) var(--ease-out)',
        userSelect: 'none',
        flexShrink: 0,
        boxSizing: 'border-box',
      }}
    >
      <div style={{ display: 'flex', flexDirection: 'column', gap: '16px' }}>
        <div
          style={{
            display: 'flex',
            flexDirection: isCollapsed ? 'column' : 'row',
            alignItems: 'center',
            justifyContent: isCollapsed ? 'center' : 'space-between',
            gap: isCollapsed ? '12px' : '8px',
            padding: isCollapsed ? '4px 0' : '0 4px',
            minHeight: '28px',
          }}
        >
          {isCollapsed ? (
            <FounderOSMark size={20} />
          ) : (
            <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
              <FounderOSMark size={20} />
              <span style={{ fontSize: '15px', color: 'var(--color-text)', letterSpacing: '-0.01em' }}>
                <span style={{ fontWeight: 600 }}>Founder</span>
                <span style={{ fontWeight: 400 }}>OS</span>
              </span>
            </div>
          )}
          {isCollapsed ? (
            <Tooltip content="Expand sidebar" position="right">
              <button
                type="button"
                onClick={onToggleCollapse}
                aria-label="Expand sidebar"
                style={{
                  background: 'transparent',
                  border: 'none',
                  color: 'var(--color-secondary)',
                  cursor: 'pointer',
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  padding: '6px',
                  borderRadius: 'var(--radius-sm)',
                  outline: 'none',
                  transition: 'color var(--duration-micro), background var(--duration-micro)',
                }}
                onMouseEnter={(e) => { e.currentTarget.style.color = 'var(--color-text)'; e.currentTarget.style.background = 'var(--color-surface-hover)'; }}
                onMouseLeave={(e) => { e.currentTarget.style.color = 'var(--color-secondary)'; e.currentTarget.style.background = 'transparent'; }}
                onFocus={(e) => { e.currentTarget.style.boxShadow = 'var(--color-focus-ring)'; }}
                onBlur={(e) => { e.currentTarget.style.boxShadow = 'none'; }}
              >
                <PanelLeft size={16} strokeWidth={1.5} />
              </button>
            </Tooltip>
          ) : (
            <button
              type="button"
              onClick={onToggleCollapse}
              aria-label="Collapse sidebar"
              style={{
                background: 'transparent',
                border: 'none',
                color: 'var(--color-secondary)',
                cursor: 'pointer',
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                padding: '6px',
                borderRadius: 'var(--radius-sm)',
                outline: 'none',
                transition: 'color var(--duration-micro), background var(--duration-micro)',
              }}
              onMouseEnter={(e) => { e.currentTarget.style.color = 'var(--color-text)'; e.currentTarget.style.background = 'var(--color-surface-hover)'; }}
              onMouseLeave={(e) => { e.currentTarget.style.color = 'var(--color-secondary)'; e.currentTarget.style.background = 'transparent'; }}
              onFocus={(e) => { e.currentTarget.style.boxShadow = 'var(--color-focus-ring)'; }}
              onBlur={(e) => { e.currentTarget.style.boxShadow = 'none'; }}
            >
              <PanelLeftClose size={16} strokeWidth={1.5} />
            </button>
          )}
        </div>

        <nav style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
          {navItems.map((item) => (
            <SidebarItemButton
              key={item.tab}
              item={item}
              IconComponent={item.icon}
              isSelected={currentTab === item.tab}
              isCollapsed={isCollapsed}
              forceHover={hoverTab === item.tab}
              forceFocus={focusTab === item.tab}
              forceTooltip={tooltipTab === item.tab}
              onClick={() => onSelectTab(item.tab)}
            />
          ))}
        </nav>
      </div>

      <div style={{ marginTop: 'auto', paddingTop: '12px', borderTop: '1px solid var(--color-hairline)' }}>
        {footerSlot}
      </div>
    </aside>
  );
};

interface SidebarItemButtonProps {
  item: NavItemDef;
  IconComponent: LucideIcon;
  isSelected: boolean;
  isCollapsed: boolean;
  forceHover?: boolean;
  forceFocus?: boolean;
  forceTooltip?: boolean;
  onClick: () => void;
}

const SidebarItemButton: React.FC<SidebarItemButtonProps> = ({
  item,
  IconComponent,
  isSelected,
  isCollapsed,
  forceHover = false,
  forceFocus = false,
  forceTooltip = false,
  onClick,
}) => {
  const [isHovered, setIsHovered] = React.useState(false);
  const showHover = isHovered || forceHover;

  const btn = (
    <button
      type="button"
      onClick={onClick}
      aria-label={item.label}
      aria-current={isSelected ? 'page' : undefined}
      onMouseEnter={() => setIsHovered(true)}
      onMouseLeave={() => setIsHovered(false)}
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: '10px',
        height: '36px',
        width: isCollapsed ? '40px' : '100%',
        margin: isCollapsed ? '0 auto' : undefined,
        padding: isCollapsed ? '0' : '0 10px',
        justifyContent: isCollapsed ? 'center' : 'flex-start',
        borderRadius: 'var(--radius-sm)',
        border: 'none',
        cursor: 'pointer',
        background: isSelected ? 'var(--color-panel)' : showHover ? 'var(--color-surface-hover)' : 'transparent',
        color: isSelected ? 'var(--color-text)' : showHover ? 'var(--color-text)' : 'var(--color-secondary)',
        fontFamily: 'var(--font-sans)',
        fontSize: 'var(--text-sm)',
        fontWeight: isSelected ? 'var(--font-medium)' : 'var(--font-regular)',
        position: 'relative',
        outline: 'none',
        boxShadow: forceFocus ? 'var(--color-focus-ring)' : 'none',
        transition: 'background var(--duration-micro), color var(--duration-micro)',
      }}
      onFocus={(e) => { e.currentTarget.style.boxShadow = 'var(--color-focus-ring)'; }}
      onBlur={(e) => { if (!forceFocus) e.currentTarget.style.boxShadow = 'none'; }}
    >
      {isSelected && (
        <span
          aria-hidden="true"
          style={{
            position: 'absolute',
            left: isCollapsed ? '-8px' : '2px',
            top: '8px',
            bottom: '8px',
            width: '3px',
            borderRadius: isCollapsed ? '0 2px 2px 0' : '2px',
            background: 'var(--color-accent)',
          }}
        />
      )}
      <IconComponent size={18} strokeWidth={1.5} />
      {!isCollapsed && <span>{item.label}</span>}
    </button>
  );

  return isCollapsed ? (
    <Tooltip content={item.label} position="right" forceVisible={forceTooltip}>{btn}</Tooltip>
  ) : btn;
};
