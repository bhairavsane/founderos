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
import { Button, Chip, SegmentedControl } from './ui';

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

  const isRec = detector.phase === 'recording' || detector.phase === 'paused';

  return (
    <div style={{ padding: '36px 44px', maxWidth: '1080px', margin: '0 auto', width: '100%', display: 'flex', flexDirection: 'column', gap: '20px' }}>
      <header style={{ display: 'flex', alignItems: 'flex-end', justifyContent: 'space-between', gap: '16px', flexWrap: 'wrap' }}>
        <div>
          <h1 style={{ fontSize: '34px', fontWeight: 400, color: 'var(--color-text)', letterSpacing: '-0.03em', margin: 0 }}>
            <span style={{ fontWeight: 300, color: 'var(--color-secondary)' }}>Meetings &amp;</span>{' '}
            <span style={{ fontWeight: 500 }}>live notes</span>
          </h1>
          <p style={{ color: 'var(--color-secondary)', fontSize: 'var(--text-sm)', margin: '6px 0 0' }}>
            Takes private notes during Zoom, Google Meet, and Teams calls without a bot joining your meeting.
          </p>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap' }}>
          <Button
            variant={detector.stealthEnabled ? 'secondary' : 'ghost'}
            size="sm"
            leftIcon={<Shield size={13} color={detector.stealthEnabled ? 'var(--color-success)' : undefined} />}
            onClick={() => void setMeetingStealth(!detector.stealthEnabled)}
          >
            {detector.stealthEnabled ? 'Stealth On' : 'Stealth Off'}
          </Button>
          {isRec ? (
            <>
              <Chip variant="danger">
                <span className="tabular">Recording · {Math.floor(detector.elapsedSecs)}s</span>
              </Chip>
              <Button variant="secondary" size="sm" leftIcon={<Flame size={13} />} onClick={onIncinerate60s}>
                Wipe 60s
              </Button>
              <Button variant="primary" size="sm" leftIcon={<Square size={12} />} onClick={() => void handleStop()} style={{ background: 'var(--color-danger-solid)', borderColor: 'var(--color-danger-solid)' }}>
                Stop &amp; Compile
              </Button>
            </>
          ) : (
            <Button variant="primary" size="sm" leftIcon={<Mic size={13} />} onClick={() => void handleManualStart()}>
              Start Manual Session
            </Button>
          )}
        </div>
      </header>

      <SttEngineBadge />
      <SubtextAndDriftStrip snapshot={detector} />

      {isRec && (
        <form onSubmit={(e) => void handleSendTurn(e)} style={{ display: 'flex', alignItems: 'center', gap: '8px', background: 'var(--color-surface)', padding: '8px 10px 8px 14px', borderRadius: 'var(--radius-lg)', border: '1px solid var(--color-hairline)', boxShadow: 'var(--shadow-raised)' }}>
          <select value={turnChannel} onChange={(e) => setTurnChannel(e.target.value as SpeakerChannel)} style={{ background: 'var(--color-panel)', color: 'var(--color-text)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-full)', padding: '6px 12px', fontSize: '12px' }}>
            <option value="you">You (Mic)</option>
            <option value="them">Them (Remote)</option>
          </select>
          <input value={noteInput} onChange={(e) => setNoteInput(e.target.value)} placeholder="Add a spoken note, question, or commitment..." style={{ flex: 1, background: 'transparent', border: 'none', outline: 'none', color: 'var(--color-text)', fontSize: '13px' }} />
          <Button type="submit" variant="primary" size="sm">Add note</Button>
        </form>
      )}

      <div style={{ display: 'grid', gridTemplateColumns: '260px 1fr', gap: '16px', alignItems: 'start' }}>
        <section style={{ background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-lg)', boxShadow: 'var(--shadow-raised)', padding: '14px', display: 'flex', flexDirection: 'column', gap: '6px' }}>
          <div style={{ fontSize: '12px', fontWeight: 500, color: 'var(--color-secondary)', padding: '4px 8px' }}>Past sessions</div>
          {meetings.length === 0 ? (
            <div style={{ fontSize: '12.5px', color: 'var(--color-secondary)', padding: '12px 8px' }}>No meetings recorded yet.</div>
          ) : (
            meetings.map((m) => {
              const selected = selectedId === m.id;
              return (
                <button key={m.id} type="button" onClick={() => setSelectedId(m.id)} style={{ textAlign: 'left', padding: '10px 12px', borderRadius: 'var(--radius-md)', border: selected ? '1px solid var(--color-hairline-highlight)' : '1px solid transparent', cursor: 'pointer', background: selected ? 'var(--color-panel)' : 'transparent', color: 'var(--color-text)' }}>
                  <div style={{ fontSize: '13px', fontWeight: selected ? 600 : 500, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{m.title}</div>
                  <div style={{ fontSize: '11px', color: 'var(--color-secondary)', marginTop: '2px' }}>{m.commitmentCount} action items · {m.contradictionCount} checks</div>
                </button>
              );
            })
          )}
        </section>

        <section style={{ background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-lg)', boxShadow: 'var(--shadow-raised)', padding: '20px', display: 'flex', flexDirection: 'column', gap: '16px' }}>
          {!dossier ? (
            <div style={{ fontSize: '13px', color: 'var(--color-secondary)' }}>Select or start a meeting to view notes and action items.</div>
          ) : (
            <>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px', flexWrap: 'wrap' }}>
                <SegmentedControl size="sm" value={dossierTab} onChange={setDossierTab} options={[{ value: 'private', label: 'Private notes' }, { value: 'external', label: 'Shareable recap' }]} />
                <Button variant="secondary" size="sm" leftIcon={<Copy size={12} />} onClick={handleCopyRecap}>{copiedRecap ? 'Copied' : 'Copy notes'}</Button>
              </div>
              <pre className="selectable-text" style={{ fontSize: '13px', fontFamily: 'var(--font-sans)', whiteSpace: 'pre-wrap', lineHeight: 1.6, color: 'var(--color-text)', background: 'var(--color-canvas)', border: '1px solid var(--color-hairline-subtle)', padding: '16px', borderRadius: 'var(--radius-md)', margin: 0 }}>
                {(dossierTab === 'private' ? dossier.privateDossierMd : dossier.externalRecapMd) || 'Recording in progress...'}
              </pre>
              {dossier.commitments.length > 0 && (
                <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
                  <h2 style={{ fontSize: '14px', fontWeight: 500, color: 'var(--color-text)', margin: 0 }}>Action items</h2>
                  {dossier.commitments.map((c) => <ActionProofCard key={c.id} item={c} onResolve={(id, st) => void handleResolve(id, st)} />)}
                </div>
              )}
            </>
          )}
        </section>
      </div>
    </div>
  );
};
