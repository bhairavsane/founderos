import React, { useState, useEffect } from 'react';
import { Minus, Square, X, Copy } from 'lucide-react';
import { FounderOSMark } from './Icons';

export const TitleBar: React.FC = () => {
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    const checkMaximized = async () => {
      try {
        const { getCurrentWebviewWindow } = await import('@tauri-apps/api/webviewWindow');
        const appWindow = getCurrentWebviewWindow();
        setIsMaximized(await appWindow.isMaximized());
        unlisten = await appWindow.onResized(async () => {
          setIsMaximized(await appWindow.isMaximized());
        });
      } catch {
        // Fallback for standalone browser preview
      }
    };
    checkMaximized();
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const handleMinimize = async () => {
    try {
      const { getCurrentWebviewWindow } = await import('@tauri-apps/api/webviewWindow');
      await getCurrentWebviewWindow().minimize();
    } catch {
      // Ignored in browser preview
    }
  };

  const handleToggleMaximize = async () => {
    try {
      const { getCurrentWebviewWindow } = await import('@tauri-apps/api/webviewWindow');
      await getCurrentWebviewWindow().toggleMaximize();
    } catch {
      // Ignored in browser preview
    }
  };

  const handleClose = async () => {
    try {
      const { getCurrentWebviewWindow } = await import('@tauri-apps/api/webviewWindow');
      await getCurrentWebviewWindow().close();
    } catch {
      // Ignored in browser preview
    }
  };

  return (
    <header
      data-tauri-drag-region
      onDoubleClick={handleToggleMaximize}
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
        height: '36px',
        background: 'var(--color-surface)',
        borderBottom: '1px solid var(--color-hairline)',
        padding: '0 8px 0 14px',
        userSelect: 'none',
        flexShrink: 0,
      }}
    >
      <div
        data-tauri-drag-region
        style={{
          display: 'flex',
          alignItems: 'center',
          gap: '8px',
        }}
      >
        <FounderOSMark size={16} />
      </div>

      <div style={{ display: 'flex', alignItems: 'center', gap: '2px' }}>
        <WindowControlButton onClick={handleMinimize} ariaLabel="Minimize">
          <Minus size={12} strokeWidth={1.5} />
        </WindowControlButton>
        <WindowControlButton onClick={handleToggleMaximize} ariaLabel={isMaximized ? 'Restore' : 'Maximize'}>
          {isMaximized ? <Copy size={11} strokeWidth={1.5} /> : <Square size={11} strokeWidth={1.5} />}
        </WindowControlButton>
        <WindowControlButton onClick={handleClose} isClose ariaLabel="Close">
          <X size={13} strokeWidth={1.5} />
        </WindowControlButton>
      </div>
    </header>
  );
};

interface WindowControlButtonProps {
  onClick: () => void;
  isClose?: boolean;
  ariaLabel: string;
  children: React.ReactNode;
}

const WindowControlButton: React.FC<WindowControlButtonProps> = ({
  onClick,
  isClose = false,
  ariaLabel,
  children,
}) => {
  const [isHovered, setIsHovered] = useState(false);
  const [isPressed, setIsPressed] = useState(false);

  const getBackground = () => {
    if (isClose) {
      if (isPressed) return 'var(--color-danger-hover)';
      if (isHovered) return 'var(--color-danger)';
      return 'transparent';
    }
    if (isPressed) return 'var(--color-surface-active)';
    if (isHovered) return 'var(--color-surface-hover)';
    return 'transparent';
  };

  const getColor = () => {
    if (isClose && (isHovered || isPressed)) return '#ffffff';
    if (isHovered) return 'var(--color-text)';
    return 'var(--color-secondary)';
  };

  return (
    <button
      type="button"
      onClick={onClick}
      aria-label={ariaLabel}
      onMouseEnter={() => setIsHovered(true)}
      onMouseLeave={() => { setIsHovered(false); setIsPressed(false); }}
      onMouseDown={() => setIsPressed(true)}
      onMouseUp={() => setIsPressed(false)}
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        justifyContent: 'center',
        width: '32px',
        height: '24px',
        borderRadius: 'var(--radius-sm)',
        background: getBackground(),
        color: getColor(),
        border: 'none',
        cursor: 'pointer',
        outline: 'none',
        transform: isPressed ? 'scale(0.92)' : 'scale(1)',
        transition: 'background var(--duration-micro), color var(--duration-micro), transform var(--duration-micro)',
      }}
    >
      {children}
    </button>
  );
};
