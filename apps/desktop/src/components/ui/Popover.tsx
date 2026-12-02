import React, { useEffect, useRef } from 'react';

export interface PopoverProps {
  isOpen: boolean;
  onClose: () => void;
  trigger: React.ReactNode;
  children: React.ReactNode;
  align?: 'left' | 'right';
  width?: number | string;
}

export const Popover: React.FC<PopoverProps> = ({
  isOpen,
  onClose,
  trigger,
  children,
  align = 'left',
  width = 300,
}) => {
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!isOpen) return;

    const handleClickOutside = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        onClose();
      }
    };

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };

    document.addEventListener('mousedown', handleClickOutside);
    document.addEventListener('keydown', handleKeyDown);
    return () => {
      document.removeEventListener('mousedown', handleClickOutside);
      document.removeEventListener('keydown', handleKeyDown);
    };
  }, [isOpen, onClose]);

  return (
    <div ref={containerRef} style={{ position: 'relative', display: 'inline-flex', width: '100%' }}>
      {trigger}
      {isOpen && (
        <div
          role="dialog"
          aria-modal="false"
          style={{
            position: 'absolute',
            bottom: 'calc(100% + 8px)',
            [align === 'left' ? 'left' : 'right']: 0,
            width: typeof width === 'number' ? `${width}px` : width,
            background: 'var(--color-panel)',
            border: '1px solid var(--color-hairline)',
            borderRadius: 'var(--radius-md)',
            boxShadow: 'var(--shadow-popover)',
            padding: 'var(--space-4)',
            zIndex: 1000,
            fontFamily: 'var(--font-sans)',
            animation: 'fade-in 120ms var(--ease-out)',
          }}
        >
          {children}
        </div>
      )}
    </div>
  );
};
