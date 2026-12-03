import React from 'react';
import { Search, MessageSquare, Video, Folder, Cpu, PanelLeftClose, PanelLeft, LucideIcon } from 'lucide-react';
import { NodraMark } from './Icons';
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
  { tab: 'search', label: 'Search', icon: Search },
  { tab: 'ask', label: 'Ask AI', icon: MessageSquare },
  { tab: 'meetings', label: 'Meetings', icon: Video },
  { tab: 'library', label: 'Library', icon: Folder },
  { tab: 'models', label: 'Settings', icon: Cpu },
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
        position: 'relative',
        zIndex: 40,
        width: isCollapsed ? 'var(--shell-sidebar-collapsed)' : 'var(--shell-sidebar-width)',
        minWidth: isCollapsed ? 'var(--shell-sidebar-collapsed)' : 'var(--shell-sidebar-width)',
        height: '100%',
        background: '#FFFFFF',
        borderRight: '1px solid var(--color-hairline)',
        display: 'flex',
        flexDirection: 'column',
        justifyContent: 'space-between',
        padding: isCollapsed ? '18px 10px' : '22px 14px',
        transition: 'width 260ms var(--ease-out), min-width 260ms var(--ease-out), padding 260ms var(--ease-out)',
        userSelect: 'none',
        flexShrink: 0,
        boxSizing: 'border-box',
      }}
    >
      <div style={{ display: 'flex', flexDirection: 'column', gap: '20px' }}>
        <div
          style={{
            display: 'flex',
            flexDirection: isCollapsed ? 'column' : 'row',
            alignItems: 'center',
            justifyContent: isCollapsed ? 'center' : 'space-between',
            gap: isCollapsed ? '12px' : '8px',
            padding: isCollapsed ? '2px 0' : '0 6px',
            minHeight: '32px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: isCollapsed ? '0px' : '9px', overflow: 'hidden', whiteSpace: 'nowrap' }}>
            <NodraMark size={20} />
            <span
              style={{
                fontSize: '15px',
                fontWeight: 500,
                color: 'var(--color-text)',
                letterSpacing: '-0.02em',
                maxWidth: isCollapsed ? '0px' : '110px',
                opacity: isCollapsed ? 0 : 1,
                overflow: 'hidden',
                transition: 'max-width 220ms var(--ease-out), opacity 180ms var(--ease-out)',
              }}
            >
              Nodra
            </span>
          </div>

          <Tooltip content={isCollapsed ? 'Expand sidebar' : 'Collapse sidebar'} position="right">
            <button
              type="button"
              onClick={onToggleCollapse}
              aria-label={isCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
              style={{
                background: 'var(--color-panel)',
                border: 'none',
                color: 'var(--color-secondary)',
                cursor: 'pointer',
                width: '32px',
                height: '32px',
                flexShrink: 0,
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                borderRadius: 'var(--radius-full)',
                transition: 'color var(--duration-micro), background var(--duration-micro)',
              }}
            >
              {isCollapsed ? <PanelLeft size={15} strokeWidth={1.6} /> : <PanelLeftClose size={15} strokeWidth={1.6} />}
            </button>
          </Tooltip>
        </div>

        <nav style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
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

      <div style={{ marginTop: 'auto', paddingTop: '14px', borderTop: '1px solid var(--color-hairline)' }}>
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
        gap: isCollapsed ? '0px' : '10px',
        height: '40px',
        width: isCollapsed ? '40px' : '100%',
        margin: isCollapsed ? '0 auto' : undefined,
        padding: isCollapsed ? '0' : '0 14px',
        justifyContent: isCollapsed ? 'center' : 'flex-start',
        borderRadius: 'var(--radius-full)',
        border: 'none',
        cursor: 'pointer',
        overflow: 'hidden',
        whiteSpace: 'nowrap',
        background: isSelected
          ? '#111317'
          : showHover
            ? 'var(--color-panel)'
            : 'transparent',
        color: isSelected ? '#FFFFFF' : showHover ? 'var(--color-text)' : 'var(--color-secondary)',
        fontFamily: 'var(--font-sans)',
        fontSize: 'var(--text-sm)',
        fontWeight: isSelected ? 'var(--font-medium)' : 'var(--font-regular)',
        boxShadow: forceFocus ? 'var(--color-focus-ring)' : isSelected ? '0 4px 14px rgba(17, 19, 23, 0.14)' : 'none',
        transition: 'width 260ms var(--ease-out), padding 260ms var(--ease-out), gap 260ms var(--ease-out), background var(--duration-micro), color var(--duration-micro), box-shadow var(--duration-micro)',
      }}
    >
      <IconComponent size={17} strokeWidth={1.65} style={{ flexShrink: 0 }} />
      <span
        style={{
          maxWidth: isCollapsed ? '0px' : '140px',
          opacity: isCollapsed ? 0 : 1,
          overflow: 'hidden',
          transition: 'max-width 220ms var(--ease-out), opacity 180ms var(--ease-out)',
        }}
      >
        {item.label}
      </span>
    </button>
  );

  return isCollapsed ? (
    <Tooltip content={item.label} position="right" forceVisible={forceTooltip}>{btn}</Tooltip>
  ) : btn;
};
