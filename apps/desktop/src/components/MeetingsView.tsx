import React, { useCallback, useEffect, useState } from 'react';
import { Copy, Flame, Mic, Shield, Square } from 'lucide-react';
import {
  CommitmentStatus,
  DetectorSnapshot,
  MeetingDossier,
  MeetingSummaryRow,
  SpeakerChannel,
} from '../types/meeting';
import {
  getMeetingDossier,
  listMeetings,
  resolveCommitment,
  setMeetingStealth,
  startMeetingRecording,
  stopMeetingRecording,
  submitMeetingTurn,
} from '../services/meetingApi';
import { ActionProofCard } from './meeting/ActionProofCard';
import { SttEngineBadge } from './meeting/SttEngineBadge';
import { SubtextAndDriftStrip } from './meeting/SubtextAndDriftStrip';

export interface MeetingsViewProps {
  detector: DetectorSnapshot;
  onIncinerate60s: () => void;
}

export const MeetingsView: React.FC<MeetingsViewProps> = ({ detector, onIncinerate60s }) => {
  const [meetings, setMeetings] = useState<MeetingSummaryRow[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [dossier, setDossier] = useState<MeetingDossier | null>(null);
  const [dossierTab, setDossierTab] = useState<'private' | 'external'>('private');
  const [noteInput, setNoteInput] = useState('');
  const [turnChannel, setTurnChannel] = useState<SpeakerChannel>('you');
  const [copiedRecap, setCopiedRecap] = useState(false);

  const refreshMeetings = useCallback(async () => {
    const rows = await listMeetings();
    setMeetings(rows);
    if (!selectedId && rows.length > 0) {
      setSelectedId(rows[0].id);
    }
  }, [selectedId]);

  useEffect(() => {
    void refreshMeetings();
  }, [refreshMeetings, detector.phase]);

  useEffect(() => {
    if (!selectedId) { setDossier(null); return; }
    void getMeetingDossier(selectedId).then(setDossier);
  }, [selectedId, detector.elapsedSecs]);

  const handleManualStart = async () => {
    await startMeetingRecording('other', 'Manual Founder Call');
    await refreshMeetings();
  };

  const handleStop = async () => {
    const res = await stopMeetingRecording();
    if (res) {
      setSelectedId(res.id);
      setDossier(res);
    }
    await refreshMeetings();
  };

  const handleSendTurn = async (e: React.FormEvent) => {
    e.preventDefault();
    const text = noteInput.trim();
    if (!text) return;
    const t = Math.max(0, detector.elapsedSecs);
    await submitMeetingTurn({
      speakerChannel: turnChannel,
      speakerLabel: turnChannel === 'you' ? 'You' : 'Counterparty',
      startSec: t,
      endSec: t + 8,
      transcript: text,
    });
    setNoteInput('');
  };

  const handleResolve = async (id: string, status: CommitmentStatus) => {
    await resolveCommitment(id, status);
    if (selectedId) {
      const updated = await getMeetingDossier(selectedId);
      setDossier(updated);
    }
  };

  const handleCopyRecap = () => {
    const text = dossierTab === 'private' ? dossier?.privateDossierMd : dossier?.externalRecapMd;
    if (text && typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(text);
      setCopiedRecap(true);
      setTimeout(() => setCopiedRecap(false), 1800);
    }
  };

  const isRec = detector.phase === 'recording';

  return (
    <div style={{ maxWidth: 'var(--content-max-width-list)', margin: '0 auto', padding: 'var(--page-padding)', display: 'flex', flexDirection: 'column', gap: '20px' }}>
      <header style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '12px', flexWrap: 'wrap' }}>
        <div>
          <h1 style={{ fontSize: 'var(--text-lg)', fontWeight: 600, color: 'var(--color-text)' }}>Meetings &amp; Live Copilot</h1>
          <p style={{ fontSize: 'var(--text-sm)', color: 'var(--color-secondary)' }}>
            Auto-detects Zoom, Google Meet, and Teams with local recall, soft alignment advisories, and proof-backed action items.
          </p>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          <button
            type="button"
            onClick={() => void setMeetingStealth(!detector.stealthEnabled)}
            style={{ display: 'inline-flex', alignItems: 'center', gap: '6px', padding: '7px 11px', borderRadius: 'var(--radius-sm)', border: '1px solid var(--color-hairline)', background: detector.stealthEnabled ? 'var(--color-success-subtle)' : 'var(--color-panel)', color: detector.stealthEnabled ? 'var(--color-success)' : 'var(--color-secondary)', fontSize: '12px', cursor: 'pointer' }}
          >
            <Shield size={13} /> {detector.stealthEnabled ? 'Stealth On' : 'Stealth Off'}
          </button>
          {isRec ? (
            <>
              <button
                type="button"
                onClick={onIncinerate60s}
                style={{ display: 'inline-flex', alignItems: 'center', gap: '6px', padding: '7px 11px', borderRadius: 'var(--radius-sm)', border: 'none', background: 'var(--color-danger-subtle)', color: 'var(--color-danger)', fontSize: '12px', fontWeight: 600, cursor: 'pointer' }}
              >
                <Flame size={13} /> Wipe 60s
              </button>
              <button
                type="button"
                onClick={() => void handleStop()}
                style={{ display: 'inline-flex', alignItems: 'center', gap: '6px', padding: '7px 12px', borderRadius: 'var(--radius-sm)', border: 'none', background: 'var(--color-danger)', color: '#fff', fontSize: '12px', fontWeight: 600, cursor: 'pointer' }}
              >
                <Square size={12} /> Stop &amp; Compile
              </button>
            </>
          ) : (
            <button
              type="button"
              onClick={() => void handleManualStart()}
              style={{ display: 'inline-flex', alignItems: 'center', gap: '6px', padding: '7px 13px', borderRadius: 'var(--radius-sm)', border: 'none', background: 'var(--color-accent)', color: '#111214', fontSize: '12px', fontWeight: 600, cursor: 'pointer' }}
            >
              <Mic size={13} /> Start Manual Session
            </button>
          )}
        </div>
      </header>

      <SttEngineBadge />
      <SubtextAndDriftStrip snapshot={detector} />

      {isRec && (
        <form onSubmit={(e) => void handleSendTurn(e)} style={{ display: 'flex', gap: '8px', background: 'var(--color-surface)', padding: '10px', borderRadius: 'var(--radius-md)', border: '1px solid var(--color-hairline)' }}>
          <select value={turnChannel} onChange={(e) => setTurnChannel(e.target.value as SpeakerChannel)} style={{ background: 'var(--color-panel)', color: 'var(--color-text)', border: '1px solid var(--color-hairline)', borderRadius: '6px', padding: '6px 8px', fontSize: '12px' }}>
            <option value="you">You (Mic)</option>
            <option value="them">Them (Remote)</option>
          </select>
          <input
            value={noteInput}
            onChange={(e) => setNoteInput(e.target.value)}
            placeholder="Log or test a live spoken turn, question, or claim..."
            style={{ flex: 1, background: 'transparent', border: 'none', outline: 'none', color: 'var(--color-text)', fontSize: '13px' }}
          />
          <button type="submit" style={{ padding: '6px 12px', borderRadius: '6px', border: 'none', background: 'var(--color-panel)', color: 'var(--color-text)', fontSize: '12px', cursor: 'pointer' }}>
            Send Turn
          </button>
        </form>
      )}

      <div style={{ display: 'grid', gridTemplateColumns: '260px 1fr', gap: '16px', alignItems: 'start' }}>
        <section style={{ background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-md)', padding: '10px', display: 'flex', flexDirection: 'column', gap: '6px' }}>
          <div style={{ fontSize: '12px', fontWeight: 600, color: 'var(--color-secondary)', padding: '4px 6px' }}>Recorded Sessions</div>
          {meetings.length === 0 ? (
            <div style={{ fontSize: '12.5px', color: 'var(--color-secondary)', padding: '12px 6px' }}>No meetings recorded yet.</div>
          ) : (
            meetings.map((m) => (
              <button
                key={m.id}
                type="button"
                onClick={() => setSelectedId(m.id)}
                style={{
                  textAlign: 'left', padding: '8px 10px', borderRadius: 'var(--radius-sm)', border: 'none', cursor: 'pointer',
                  background: selectedId === m.id ? 'var(--color-panel)' : 'transparent', color: 'var(--color-text)',
                }}
              >
                <div style={{ fontSize: '13px', fontWeight: 500, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{m.title}</div>
                <div style={{ fontSize: '11px', color: 'var(--color-secondary)' }}>{m.commitmentCount} action proofs · {m.contradictionCount} checks</div>
              </button>
            ))
          )}
        </section>

        <section style={{ background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-md)', padding: '16px', display: 'flex', flexDirection: 'column', gap: '14px' }}>
          {!dossier ? (
            <div style={{ fontSize: '13px', color: 'var(--color-secondary)' }}>Select or start a meeting to view Action Proofs and Dossier.</div>
          ) : (
            <>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px', flexWrap: 'wrap' }}>
                <div style={{ display: 'flex', gap: '6px' }}>
                  <button type="button" onClick={() => setDossierTab('private')} style={{ padding: '5px 10px', borderRadius: '6px', border: 'none', cursor: 'pointer', fontSize: '12px', fontWeight: 600, background: dossierTab === 'private' ? 'var(--color-accent-subtle)' : 'var(--color-panel)', color: dossierTab === 'private' ? 'var(--color-accent)' : 'var(--color-secondary)' }}>
                    Founder Truth (Private)
                  </button>
                  <button type="button" onClick={() => setDossierTab('external')} style={{ padding: '5px 10px', borderRadius: '6px', border: 'none', cursor: 'pointer', fontSize: '12px', fontWeight: 600, background: dossierTab === 'external' ? 'var(--color-accent-subtle)' : 'var(--color-panel)', color: dossierTab === 'external' ? 'var(--color-accent)' : 'var(--color-secondary)' }}>
                    Client-Safe Recap
                  </button>
                </div>
                <button type="button" onClick={handleCopyRecap} style={{ display: 'inline-flex', alignItems: 'center', gap: '5px', padding: '5px 10px', borderRadius: '6px', border: '1px solid var(--color-hairline)', background: 'transparent', color: 'var(--color-text)', fontSize: '12px', cursor: 'pointer' }}>
                  <Copy size={12} /> {copiedRecap ? 'Copied' : 'Copy View'}
                </button>
              </div>

              <pre className="selectable-text" style={{ fontSize: '12.5px', fontFamily: 'var(--font-sans)', whiteSpace: 'pre-wrap', lineHeight: 1.55, color: 'var(--color-text)', background: 'var(--color-panel)', padding: '12px', borderRadius: 'var(--radius-sm)' }}>
                {(dossierTab === 'private' ? dossier.privateDossierMd : dossier.externalRecapMd) || 'Recording in progress...'}
              </pre>

              {dossier.commitments.length > 0 && (
                <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
                  <h2 style={{ fontSize: '13px', fontWeight: 600, color: 'var(--color-text)' }}>Action Proofs</h2>
                  {dossier.commitments.map((c) => (
                    <ActionProofCard key={c.id} item={c} onResolve={(id, st) => void handleResolve(id, st)} />
                  ))}
                </div>
              )}
            </>
          )}
        </section>
      </div>
    </div>
  );
};
