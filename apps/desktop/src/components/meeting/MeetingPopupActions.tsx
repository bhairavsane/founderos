import React from 'react';
import { Flame, Mic, PanelRightOpen, Pause, Play, Square, X } from 'lucide-react';

const iconBtnBase: React.CSSProperties = {
  display: 'inline-flex',
  alignItems: 'center',
  justifyContent: 'center',
  gap: '5px',
  borderRadius: 'var(--radius-full)',
  fontSize: '12px',
  fontWeight: 500,
  cursor: 'pointer',
  lineHeight: 1,
};

interface MeetingPopupActionsProps {
  isActiveSession: boolean;
  isPaused: boolean;
  onStart: () => void;
  onPause?: () => void;
  onResume?: () => void;
  onDismiss: () => void;
  onOpenCopilot: () => void;
  onIncinerate60s: () => void;
  onStop: () => void;
}

export const MeetingPopupActions: React.FC<MeetingPopupActionsProps> = ({
  isActiveSession,
  isPaused,
  onStart,
  onPause,
  onResume,
  onDismiss,
  onOpenCopilot,
  onIncinerate60s,
  onStop,
}) => {
  if (!isActiveSession) {
    return (
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px' }}>
        <button
          type="button"
          onClick={onOpenCopilot}
          style={{ ...iconBtnBase, padding: '7px 11px', border: 'none', background: 'transparent', color: 'var(--color-secondary)' }}
        >
          <PanelRightOpen size={13} /> Open Meetings
        </button>
        <div style={{ display: 'flex', gap: '8px' }}>
          <button
            type="button"
            onClick={onDismiss}
            style={{
              ...iconBtnBase,
              padding: '7px 13px',
              border: '1px solid var(--color-hairline)',
              background: 'var(--color-surface)',
              color: 'var(--color-secondary)',
            }}
          >
            <X size={12} /> Ignore
          </button>
          <button
            type="button"
            onClick={onStart}
            style={{
              ...iconBtnBase,
              padding: '7px 15px',
              border: 'none',
              background: '#111317',
              color: '#FFFFFF',
              boxShadow: '0 6px 16px -6px rgba(17, 19, 23, 0.35)',
            }}
          >
            <Mic size={13} /> Transcribe
          </button>
        </div>
      </div>
    );
  }

  return (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '6px', flexWrap: 'wrap' }}>
      <div style={{ display: 'flex', gap: '6px' }}>
        <button
          type="button"
          onClick={isPaused ? onResume : onPause}
          style={{
            ...iconBtnBase,
            padding: '6px 11px',
            border: '1px solid var(--color-hairline)',
            background: 'var(--color-surface)',
            color: 'var(--color-text)',
          }}
        >
          {isPaused ? <><Play size={12} /> Resume</> : <><Pause size={12} /> Pause</>}
        </button>
        <button
          type="button"
          onClick={onIncinerate60s}
          title="Wipe last 60s from RAM and storage"
          style={{
            ...iconBtnBase,
            padding: '6px 10px',
            border: 'none',
            background: 'var(--color-danger-subtle)',
            color: 'var(--color-danger)',
          }}
        >
          <Flame size={12} /> Wipe 60s
        </button>
      </div>
      <div style={{ display: 'flex', gap: '6px' }}>
        <button
          type="button"
          onClick={onOpenCopilot}
          style={{ ...iconBtnBase, padding: '6px 11px', border: 'none', background: 'var(--color-panel)', color: 'var(--color-text)' }}
        >
          <PanelRightOpen size={12} /> Notes
        </button>
        <button
          type="button"
          onClick={onStop}
          style={{ ...iconBtnBase, padding: '6px 12px', border: 'none', background: 'var(--color-danger)', color: '#FFFFFF' }}
        >
          <Square size={11} /> Stop
        </button>
      </div>
    </div>
  );
};
