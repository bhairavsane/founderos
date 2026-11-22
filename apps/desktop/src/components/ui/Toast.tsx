import React, { useEffect } from 'react';
import { CheckCircle2, AlertTriangle, XCircle, Info } from 'lucide-react';

export type ToastVariant = 'info' | 'success' | 'warning' | 'error';

export interface ToastProps {
  message: string;
  variant?: ToastVariant;
  durationMs?: number;
  onDismiss: () => void;
}

export const Toast: React.FC<ToastProps> = ({
  message,
  variant = 'info',
  durationMs = 4000,
  onDismiss,
}) => {
  useEffect(() => {
    const timer = setTimeout(onDismiss, durationMs);
    return () => clearTimeout(timer);
  }, [durationMs, onDismiss]);

  const getIcon = () => {
    switch (variant) {
      case 'success':
        return <CheckCircle2 size={16} color="var(--color-success)" />;
      case 'warning':
        return <AlertTriangle size={16} color="var(--color-warning)" />;
      case 'error':
        return <XCircle size={16} color="var(--color-danger)" />;
      case 'info':
      default:
        return <Info size={16} color="var(--color-secondary)" />;
    }
  };

  return (
    <div
      role="status"
      aria-live="polite"
      style={{
        position: 'fixed',
        bottom: '24px',
        right: '24px',
        zIndex: 10000,
        display: 'flex',
        alignItems: 'center',
        gap: '10px',
        background: 'var(--color-panel)',
        border: '1px solid var(--color-hairline)',
        borderRadius: 'var(--radius-md)',
        padding: '10px 16px',
        boxShadow: 'var(--shadow-menu)',
        fontSize: 'var(--text-sm)',
        color: 'var(--color-text)',
        fontFamily: 'var(--font-sans)',
      }}
    >
      {getIcon()}
      <span>{message}</span>
      <button
        onClick={onDismiss}
        aria-label="Dismiss toast"
        style={{
          background: 'transparent',
          border: 'none',
          color: 'var(--color-secondary)',
          cursor: 'pointer',
          padding: '2px',
          marginLeft: '8px',
        }}
      >
        ✕
      </button>
    </div>
  );
};
