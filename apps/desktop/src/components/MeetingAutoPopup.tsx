import React from 'react';
import { Shield, X } from 'lucide-react';
import { DetectorSnapshot, MeetingPlatform } from '../types/meeting';
import { MeetingPopupActions } from './meeting/MeetingPopupActions';

export interface MeetingAutoPopupProps {
  snapshot: DetectorSnapshot;
  standalone?: boolean;
  onStart: () => void;
  onPause?: () => void;
  onResume?: () => void;
  onDismiss: () => void;
  onOpenCopilot: () => void;
  onIncinerate60s: () => void;
  onStop: () => void;
}

export function formatPlatformLabel(p?: MeetingPlatform | null): string {
  if (p === 'google_meet') return 'Google Meet';
  if (p === 'ms_teams') return 'Microsoft Teams';
  if (p === 'zoom') return 'Zoom';
  return 'Active Call';
}

function formatElapsed(secs: number): string {
  const total = Math.max(0, Math.floor(secs));
  const mins = Math.floor(total / 60);
  const rem = total % 60;
  return `${mins}:${rem.toString().padStart(2, '0')}`;
}

const WAVE_BARS = [
  { height: 8, delay: '0ms' },
  { height: 14, delay: '120ms' },
  { height: 11, delay: '240ms' },
  { height: 15, delay: '360ms' },
  { height: 9, delay: '480ms' },
];

export const MeetingAutoPopup: React.FC<MeetingAutoPopupProps> = ({
  snapshot,
  standalone = false,
  onStart,
  onPause,
  onResume,
  onDismiss,
  onOpenCopilot,
  onIncinerate60s,
  onStop,
}) => {
  if (snapshot.phase !== 'pre_roll_prompt' && snapshot.phase !== 'recording' && snapshot.phase !== 'paused') {
    return null;
  }

  const isRecording = snapshot.phase === 'recording';
  const isPaused = snapshot.phase === 'paused';
  const isActiveSession = isRecording || isPaused;
  const flash = snapshot.brainLoad;
  const openCount = flash ? flash.openByMe + flash.openToMe : 0;
  const waveSpeed = isRecording ? '0.95s' : '2.1s';

  return (
    <aside
      aria-label="Meeting assistant popup"
      role="status"
      style={{
        position: standalone ? 'relative' : 'fixed',
        top: standalone ? undefined : '16px',
        right: standalone ? undefined : '16px',
        width: standalone ? '100%' : '372px',
        height: standalone ? '100%' : undefined,
        boxSizing: 'border-box',
        zIndex: 60,
        background: 'linear-gradient(180deg, rgba(255, 255, 255, 0.97) 0%, rgba(244, 245, 243, 0.98) 100%)',
        border: '1px solid rgba(17, 19, 23, 0.1)',
        borderRadius: '20px',
        boxShadow: standalone ? '0 10px 28px -8px rgba(17, 19, 23, 0.18)' : 'var(--shadow-sheet)',
        padding: '16px 18px',
        display: 'flex',
        flexDirection: 'column',
        justifyContent: 'space-between',
        gap: '12px',
      }}
    >
      <div
        data-tauri-drag-region={standalone ? true : undefined}
        style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '10px', cursor: standalone ? 'grab' : 'default' }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0 }}>
          <span aria-hidden="true" style={{ display: 'inline-flex', alignItems: 'center', gap: '2.5px', height: '16px', padding: '0 2px' }}>
            {WAVE_BARS.map((bar, idx) => (
              <span
                key={idx}
                style={{
                  width: '2.5px',
                  height: `${bar.height}px`,
                  borderRadius: '999px',
                  background: isRecording ? 'var(--color-danger)' : isPaused ? 'var(--color-warning)' : 'var(--color-accent)',
                  transformOrigin: 'center',
                  transform: isPaused ? 'scaleY(0.35)' : undefined,
                  animation: isPaused ? 'none' : `nodraWave ${waveSpeed} ease-in-out ${bar.delay} infinite`,
                }}
              />
            ))}
          </span>
          <span style={{ fontSize: '12px', fontWeight: 600, color: 'var(--color-text)' }}>
            {formatPlatformLabel(snapshot.platform)}
          </span>
          <span
            style={{
              fontSize: '10.5px',
              fontWeight: 500,
              padding: '2px 7px',
              borderRadius: '999px',
              background: isRecording ? 'var(--color-danger-subtle)' : isPaused ? 'var(--color-panel)' : 'rgba(72, 168, 158, 0.12)',
              color: isRecording ? 'var(--color-danger)' : isPaused ? 'var(--color-warning)' : 'var(--color-accent)',
            }}
          >
            {isRecording ? 'Transcribing' : isPaused ? 'Paused' : 'Call detected'}
          </span>
          {snapshot.stealthEnabled && (
            <span title="Hidden from screen share" style={{ display: 'inline-flex', alignItems: 'center', gap: '3px', fontSize: '10.5px', color: 'var(--color-success)' }}>
              <Shield size={11} /> Stealth
            </span>
          )}
        </div>
        {!isActiveSession && (
          <button
            type="button"
            aria-label="Dismiss meeting popup"
            onClick={onDismiss}
            style={{
              background: 'var(--color-panel)', border: 'none', borderRadius: 'var(--radius-full)',
              width: '24px', height: '24px', color: 'var(--color-secondary)', cursor: 'pointer',
              display: 'inline-flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0,
            }}
          >
            <X size={13} />
          </button>
        )}
      </div>

      <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
        <div style={{ display: 'flex', alignItems: 'baseline', justifyContent: 'space-between', gap: '8px' }}>
          <div style={{ fontSize: '15px', fontWeight: 600, color: 'var(--color-text)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
            {snapshot.title || formatPlatformLabel(snapshot.platform)}
          </div>
          {isActiveSession && (
            <span className="tabular" style={{ fontSize: '12px', fontWeight: 500, color: 'var(--color-secondary)', flexShrink: 0 }}>
              {formatElapsed(snapshot.elapsedSecs)}
            </span>
          )}
        </div>

        {!isActiveSession ? (
          <div style={{ background: 'var(--color-canvas)', border: '1px solid var(--color-hairline)', borderRadius: '12px', padding: '10px 12px', display: 'flex', flexDirection: 'column', gap: '4px', fontSize: '12px', lineHeight: 1.45 }}>
            {flash && (flash.lastMeetingTitle || openCount > 0 || flash.previousSealedNote) ? (
              <>
                {flash.lastMeetingTitle && (
                  <div style={{ color: 'var(--color-text)', fontWeight: 500 }}>Last call: {flash.lastMeetingTitle}</div>
                )}
                <div style={{ color: 'var(--color-secondary)' }}>
                  {openCount > 0
                    ? `${openCount} open follow-up${openCount === 1 ? '' : 's'}${flash.driftedCount > 0 ? ` · ${flash.driftedCount} overdue` : ''}`
                    : (flash.previousSealedNote || 'Private on-device transcription ready.')}
                </div>
              </>
            ) : (
              <div style={{ color: 'var(--color-secondary)' }}>
                {snapshot.preRollSecs >= 1
                  ? `Listening privately · ${Math.round(snapshot.preRollSecs)}s pre-roll ready on your Mac.`
                  : 'Transcribe this call privately on your Mac. Nothing leaves your device.'}
              </div>
            )}
          </div>
        ) : snapshot.sttWarning ? (
          <div style={{ fontSize: '11.5px', color: 'var(--color-warning)', background: 'var(--color-canvas)', border: '1px solid var(--color-hairline)', borderRadius: '10px', padding: '8px 10px', lineHeight: 1.4 }}>
            {snapshot.sttWarning}
          </div>
        ) : (
          <div style={{ fontSize: '12px', color: 'var(--color-secondary)', lineHeight: 1.4 }}>
            {isPaused
              ? 'Transcription paused. Resume anytime without losing this session.'
              : 'Capturing private notes & action items on your device.'}
          </div>
        )}
      </div>

      <MeetingPopupActions
        isActiveSession={isActiveSession}
        isPaused={isPaused}
        onStart={onStart}
        onPause={onPause}
        onResume={onResume}
        onDismiss={onDismiss}
        onOpenCopilot={onOpenCopilot}
        onIncinerate60s={onIncinerate60s}
        onStop={onStop}
      />
    </aside>
  );
};
