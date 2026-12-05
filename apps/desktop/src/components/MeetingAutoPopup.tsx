import React from 'react';
import { Flame, Mic, Shield, Sparkles, X } from 'lucide-react';
import { DetectorSnapshot, MeetingPlatform } from '../types/meeting';

export interface MeetingAutoPopupProps {
  snapshot: DetectorSnapshot;
  standalone?: boolean;
  onStart: () => void;
  onDismiss: () => void;
  onOpenCopilot: () => void;
  onIncinerate60s: () => void;
  onStop: () => void;
}

export function formatPlatformLabel(p?: MeetingPlatform | null): string {
  if (p === 'google_meet') return 'Google Meet';
  if (p === 'ms_teams') return 'Microsoft Teams';
  if (p === 'zoom') return 'Zoom';
  return 'Call Detected';
}

export const MeetingAutoPopup: React.FC<MeetingAutoPopupProps> = ({
  snapshot,
  standalone = false,
  onStart,
  onDismiss,
  onOpenCopilot,
  onIncinerate60s,
  onStop,
}) => {
  if (snapshot.phase !== 'pre_roll_prompt' && snapshot.phase !== 'recording') {
    return null;
  }

  const isRecording = snapshot.phase === 'recording';
  const flash = snapshot.brainLoad;

  return (
    <aside
      aria-label="Meeting assistant popup"
      role="status"
      style={{
        position: standalone ? 'relative' : 'fixed',
        top: standalone ? undefined : '16px',
        right: standalone ? undefined : '16px',
        width: standalone ? '100%' : '360px',
        height: standalone ? '100%' : undefined,
        boxSizing: 'border-box',
        zIndex: 60,
        background: 'var(--color-surface)',
        border: '1px solid var(--color-hairline-highlight)',
        borderRadius: 'var(--radius-xl)',
        boxShadow: standalone ? 'none' : 'var(--shadow-sheet)',
        padding: '18px',
        display: 'flex',
        flexDirection: 'column',
        justifyContent: 'space-between',
        gap: '12px',
      }}
    >
      <div
        data-tauri-drag-region={standalone ? true : undefined}
        style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px', cursor: standalone ? 'grab' : 'default' }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0 }}>
          <span
            style={{
              width: '8px',
              height: '8px',
              borderRadius: '9999px',
              background: isRecording ? 'var(--color-danger)' : 'var(--color-accent)',
              flexShrink: 0,
            }}
          />
          <span style={{ fontSize: '12px', fontWeight: 500, color: 'var(--color-text)' }}>
            {formatPlatformLabel(snapshot.platform)}
          </span>
          {snapshot.stealthEnabled && (
            <span title="Hidden from screen share" style={{ display: 'inline-flex', alignItems: 'center', gap: '3px', fontSize: '11px', color: 'var(--color-success)' }}>
              <Shield size={11} /> Stealth
            </span>
          )}
        </div>
        {!isRecording && (
          <button
            type="button"
            aria-label="Dismiss meeting popup"
            onClick={onDismiss}
            style={{ background: 'var(--color-panel)', border: 'none', borderRadius: 'var(--radius-full)', width: '24px', height: '24px', color: 'var(--color-secondary)', cursor: 'pointer', display: 'inline-flex', alignItems: 'center', justifyContent: 'center' }}
          >
            <X size={13} />
          </button>
        )}
      </div>

      <div style={{ fontSize: '14px', fontWeight: 500, color: 'var(--color-text)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
        {snapshot.title || 'Active conversation'}
      </div>

      {!isRecording && flash && (
        <div style={{ background: 'var(--color-canvas)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-md)', padding: '12px 14px', display: 'flex', flexDirection: 'column', gap: '5px', fontSize: '12px' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: '6px', color: 'var(--color-text)', fontWeight: 500 }}>
            <Sparkles size={12} />
            <span>15s Brain-Load Flashcard</span>
          </div>
          {flash.previousSealedNote && (
            <div style={{ color: 'var(--color-success)' }}>{flash.previousSealedNote}</div>
          )}
          {flash.lastMeetingTitle && (
            <div style={{ color: 'var(--color-secondary)' }}>Last: {flash.lastMeetingTitle}</div>
          )}
          <div style={{ color: 'var(--color-text)' }}>
            Open: {flash.openByMe} by you · {flash.openToMe} to you
            {flash.driftedCount > 0 ? ` · ${flash.driftedCount} drifted` : ''}
          </div>
        </div>
      )}

      {isRecording && snapshot.sttWarning && (
        <div style={{ fontSize: '11.5px', color: 'var(--color-warning)', background: 'var(--color-canvas)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-sm)', padding: '7px 9px' }}>
          {snapshot.sttWarning}
        </div>
      )}

      {!isRecording ? (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px' }}>
          <span className="tabular" style={{ fontSize: '11px', color: 'var(--color-secondary)' }}>
            Pre-roll buffered: {Math.round(snapshot.preRollSecs)}s
          </span>
          <div style={{ display: 'flex', gap: '8px' }}>
            <button
              type="button"
              onClick={onDismiss}
              style={{
                padding: '6px 14px', borderRadius: 'var(--radius-full)', border: '1px solid var(--color-hairline)',
                background: 'var(--color-surface)', color: 'var(--color-secondary)', fontSize: '12px', cursor: 'pointer',
              }}
            >
              Ignore
            </button>
            <button
              type="button"
              onClick={onStart}
              style={{
                display: 'inline-flex', alignItems: 'center', gap: '6px',
                padding: '6px 14px', borderRadius: 'var(--radius-full)', border: 'none',
                background: '#111317', color: '#FFFFFF', fontSize: '12px', fontWeight: 500, cursor: 'pointer',
              }}
            >
              <Mic size={13} /> Start Notes
            </button>
          </div>
        </div>
      ) : (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '6px', flexWrap: 'wrap' }}>
          <span className="tabular" style={{ fontSize: '12px', color: 'var(--color-secondary)' }}>
            Live · {Math.floor(snapshot.elapsedSecs)}s
          </span>
          <div style={{ display: 'flex', gap: '6px' }}>
            <button
              type="button"
              onClick={onIncinerate60s}
              title="Wipe last 60s from RAM and storage"
              style={{
                display: 'inline-flex', alignItems: 'center', gap: '4px',
                padding: '5px 10px', borderRadius: 'var(--radius-full)', border: 'none',
                background: 'var(--color-danger-subtle)', color: 'var(--color-danger)', fontSize: '11px', fontWeight: 500, cursor: 'pointer',
              }}
            >
              <Flame size={12} /> Wipe 60s
            </button>
            <button
              type="button"
              onClick={onOpenCopilot}
              style={{
                padding: '5px 12px', borderRadius: 'var(--radius-full)', border: 'none',
                background: 'var(--color-panel)', color: 'var(--color-text)', fontSize: '11px', cursor: 'pointer',
              }}
            >
              Copilot
            </button>
            <button
              type="button"
              onClick={onStop}
              style={{
                padding: '5px 12px', borderRadius: 'var(--radius-full)', border: 'none',
                background: 'var(--color-danger)', color: '#ffffff', fontSize: '11px', fontWeight: 500, cursor: 'pointer',
              }}
            >
              Stop
            </button>
          </div>
        </div>
      )}
    </aside>
  );
};
