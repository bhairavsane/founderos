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

const LIVE_WAVE = [28, 44, 68, 92, 80, 96, 72, 54, 78, 88, 60, 42, 50, 34, 26, 38];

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
    if (!selectedId && rows.length > 0) setSelectedId(rows[0].id);
  }, [selectedId]);

  useEffect(() => { void refreshMeetings(); }, [refreshMeetings, detector.phase]);

  useEffect(() => {
    if (!selectedId) { setDossier(null); return; }
    void getMeetingDossier(selectedId).then(setDossier);
  }, [selectedId, detector.elapsedSecs]);

  const handleManualStart = async () => {
    await startMeetingRecording('other', 'Manual Meeting');
    await refreshMeetings();
  };

  const handleStop = async () => {
    const res = await stopMeetingRecording();
    if (res) { setSelectedId(res.id); setDossier(res); }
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
    if (selectedId) setDossier(await getMeetingDossier(selectedId));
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
    <div style={{ maxWidth: 'var(--content-max-width-list)', margin: '0 auto', padding: '36px 44px', display: 'flex', flexDirection: 'column', gap: '20px' }}>
      {/* Midnight-Slate Live Meeting Stage (Ref 3 adaptation) */}
      <header style={{ background: 'var(--surface-slate-media)', borderRadius: 'var(--radius-xl)', padding: '26px 28px', color: '#FFFFFF', display: 'flex', flexDirection: 'column', gap: '18px', boxShadow: '0 24px 56px -16px rgba(10, 14, 22, 0.25)' }}>
        <div style={{ display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: '14px', flexWrap: 'wrap' }}>
          <div>
            <h1 style={{ fontSize: '30px', fontWeight: 300, color: '#FFFFFF', letterSpacing: '-0.025em', margin: 0 }}>
              Meetings &amp; <span style={{ fontWeight: 500 }}>live notes</span>
            </h1>
            <p style={{ fontSize: 'var(--text-xs)', color: 'rgba(255, 255, 255, 0.65)', marginTop: '4px' }}>
              Takes private notes during Zoom, Google Meet, and Teams calls without a bot joining your meeting.
            </p>
          </div>
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap' }}>
            <button
              type="button"
              onClick={() => void setMeetingStealth(!detector.stealthEnabled)}
              style={{ display: 'inline-flex', alignItems: 'center', gap: '6px', padding: '7px 14px', borderRadius: 'var(--radius-full)', border: '1px solid rgba(255, 255, 255, 0.14)', background: detector.stealthEnabled ? 'rgba(104, 199, 155, 0.2)' : 'rgba(255, 255, 255, 0.08)', color: detector.stealthEnabled ? '#8CE5B9' : 'rgba(255, 255, 255, 0.75)', fontSize: '12px', cursor: 'pointer' }}
            >
              <Shield size={13} /> {detector.stealthEnabled ? 'Stealth On' : 'Stealth Off'}
            </button>
            {isRec ? (
              <>
                <button type="button" onClick={onIncinerate60s} style={{ display: 'inline-flex', alignItems: 'center', gap: '6px', padding: '7px 14px', borderRadius: 'var(--radius-full)', border: 'none', background: 'rgba(242, 106, 141, 0.2)', color: '#FDA4AF', fontSize: '12px', fontWeight: 500, cursor: 'pointer' }}>
                  <Flame size={13} /> Wipe 60s
                </button>
                <button type="button" onClick={() => void handleStop()} style={{ display: 'inline-flex', alignItems: 'center', gap: '6px', padding: '7px 16px', borderRadius: 'var(--radius-full)', border: 'none', background: '#F26A8D', color: '#fff', fontSize: '12px', fontWeight: 500, cursor: 'pointer' }}>
                  <Square size={12} /> Stop &amp; Compile
                </button>
              </>
            ) : (
              <button type="button" onClick={() => void handleManualStart()} style={{ display: 'inline-flex', alignItems: 'center', gap: '6px', padding: '7px 16px', borderRadius: 'var(--radius-full)', border: 'none', background: '#68C79B', color: '#0D1118', fontSize: '12px', fontWeight: 500, cursor: 'pointer' }}>
                <Mic size={13} /> Start Manual Session
              </button>
            )}
          </div>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: '5px', height: '32px' }}>
          {LIVE_WAVE.map((h, i) => (
            <div key={i} style={{ flex: 1, height: `${isRec ? h : Math.max(18, Math.round(h * 0.45))}%`, borderRadius: '999px', background: i < 9 ? 'linear-gradient(180deg, #FFA686 0%, #F26A8D 100%)' : 'rgba(255, 255, 255, 0.14)' }} />
          ))}
        </div>
      </header>

      <SttEngineBadge />
      <SubtextAndDriftStrip snapshot={detector} />

      {isRec && (
        <form onSubmit={(e) => void handleSendTurn(e)} style={{ display: 'flex', gap: '8px', background: 'var(--color-surface)', padding: '8px 10px 8px 16px', borderRadius: 'var(--radius-full)', border: '1px solid var(--color-hairline)', boxShadow: 'var(--shadow-raised)' }}>
          <select value={turnChannel} onChange={(e) => setTurnChannel(e.target.value as SpeakerChannel)} style={{ background: 'var(--color-panel)', color: 'var(--color-text)', border: 'none', borderRadius: 'var(--radius-full)', padding: '5px 12px', fontSize: '12px' }}>
            <option value="you">You (Mic)</option>
            <option value="them">Them (Remote)</option>
          </select>
          <input value={noteInput} onChange={(e) => setNoteInput(e.target.value)} placeholder="Add a spoken note, question, or commitment..." style={{ flex: 1, background: 'transparent', border: 'none', outline: 'none', color: 'var(--color-text)', fontSize: '13px' }} />
          <button type="submit" style={{ padding: '6px 16px', borderRadius: 'var(--radius-full)', border: 'none', background: '#111317', color: '#FFFFFF', fontSize: '12px', fontWeight: 500, cursor: 'pointer' }}>
            Add note
          </button>
        </form>
      )}

      <div style={{ display: 'grid', gridTemplateColumns: '260px 1fr', gap: '16px', alignItems: 'start' }}>
        <section style={{ background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-lg)', boxShadow: 'var(--shadow-raised)', padding: '14px', display: 'flex', flexDirection: 'column', gap: '6px' }}>
          <div style={{ fontSize: '12px', fontWeight: 500, color: 'var(--color-secondary)', padding: '4px 8px' }}>Past sessions</div>
          {meetings.length === 0 ? (
            <div style={{ fontSize: '12.5px', color: 'var(--color-secondary)', padding: '12px 8px' }}>No meetings recorded yet.</div>
          ) : (
            meetings.map((m) => (
              <button
                key={m.id}
                type="button"
                onClick={() => setSelectedId(m.id)}
                style={{
                  textAlign: 'left', padding: '10px 12px', borderRadius: 'var(--radius-md)', border: 'none', cursor: 'pointer',
                  background: selectedId === m.id ? '#111317' : 'transparent',
                  color: selectedId === m.id ? '#FFFFFF' : 'var(--color-text)',
                }}
              >
                <div style={{ fontSize: '13px', fontWeight: 500, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{m.title}</div>
                <div style={{ fontSize: '11px', color: selectedId === m.id ? 'rgba(255,255,255,0.7)' : 'var(--color-secondary)', marginTop: '2px' }}>{m.commitmentCount} action items · {m.contradictionCount} checks</div>
              </button>
            ))
          )}
        </section>

        <section style={{ background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-lg)', boxShadow: 'var(--shadow-raised)', padding: '20px', display: 'flex', flexDirection: 'column', gap: '16px' }}>
          {!dossier ? (
            <div style={{ fontSize: '13px', color: 'var(--color-secondary)' }}>Select or start a meeting to view notes and action items.</div>
          ) : (
            <>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px', flexWrap: 'wrap' }}>
                <div style={{ display: 'inline-flex', gap: '4px', padding: '3px', borderRadius: 'var(--radius-full)', background: 'var(--color-panel)' }}>
                  <button type="button" onClick={() => setDossierTab('private')} style={{ padding: '5px 14px', borderRadius: 'var(--radius-full)', border: 'none', cursor: 'pointer', fontSize: '12px', fontWeight: 500, background: dossierTab === 'private' ? '#111317' : 'transparent', color: dossierTab === 'private' ? '#FFFFFF' : 'var(--color-secondary)' }}>
                    Private notes
                  </button>
                  <button type="button" onClick={() => setDossierTab('external')} style={{ padding: '5px 14px', borderRadius: 'var(--radius-full)', border: 'none', cursor: 'pointer', fontSize: '12px', fontWeight: 500, background: dossierTab === 'external' ? '#111317' : 'transparent', color: dossierTab === 'external' ? '#FFFFFF' : 'var(--color-secondary)' }}>
                    Shareable recap
                  </button>
                </div>
                <button type="button" onClick={handleCopyRecap} style={{ display: 'inline-flex', alignItems: 'center', gap: '5px', padding: '6px 14px', borderRadius: 'var(--radius-full)', border: '1px solid var(--color-hairline)', background: 'var(--color-surface)', color: 'var(--color-text)', fontSize: '12px', cursor: 'pointer' }}>
                  <Copy size={12} /> {copiedRecap ? 'Copied' : 'Copy notes'}
                </button>
              </div>

              <pre className="selectable-text" style={{ fontSize: '13px', fontFamily: 'var(--font-sans)', whiteSpace: 'pre-wrap', lineHeight: 1.6, color: 'var(--color-text)', background: 'var(--color-canvas)', padding: '16px', borderRadius: 'var(--radius-md)' }}>
                {(dossierTab === 'private' ? dossier.privateDossierMd : dossier.externalRecapMd) || 'Recording in progress...'}
              </pre>

              {dossier.commitments.length > 0 && (
                <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
                  <h2 style={{ fontSize: '14px', fontWeight: 500, color: 'var(--color-text)' }}>Action items</h2>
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
