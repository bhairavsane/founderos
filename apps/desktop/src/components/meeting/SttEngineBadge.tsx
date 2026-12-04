import React, { useEffect, useState } from 'react';
import { CheckCircle2, Download, Mic } from 'lucide-react';
import { SttStatusPayload } from '../../types/meeting';
import { downloadSttModel, getSttStatus, installSttRuntime } from '../../services/meetingApi';
import { cancelDownload, listenToDownloadProgress } from '../../services/api';
import { Button } from '../ui/Button';
import { Chip } from '../ui/Chip';
import { Progress } from '../ui/Progress';

export const SttEngineBadge: React.FC = () => {
  const [stt, setStt] = useState<SttStatusPayload | null>(null);
  const [busyMode, setBusyMode] = useState<'parakeet' | 'runtime' | null>(null);
  const [progress, setProgress] = useState(0);
  const [progressText, setProgressText] = useState('');
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    void getSttStatus().then(setStt);
  }, []);

  useEffect(() => {
    if (!busyMode) return;
    let unlisten: (() => void) | null = null;
    void listenToDownloadProgress((p) => {
      const m = p.modelName.toLowerCase();
      if (!m.includes('parakeet') && !m.includes('sherpa')) return;
      const pct = typeof p.percentage === 'number' && !isNaN(p.percentage) ? p.percentage : 0;
      const dlMb = ((p.downloadedBytes || 0) / (1024 * 1024)).toFixed(0);
      const totalMb = ((p.totalBytes || 0) / (1024 * 1024)).toFixed(0);
      const spd = typeof p.speedMbps === 'number' && p.speedMbps > 0 ? ` · ${p.speedMbps.toFixed(1)} MB/s` : '';
      setProgress(pct);
      setProgressText(`${dlMb} / ${totalMb} MB (${pct.toFixed(0)}%${spd})`);
    }).then((fn) => { unlisten = fn; });
    return () => { unlisten?.(); };
  }, [busyMode]);

  if (!stt) return null;

  const handleInstall = async (kind: 'parakeet' | 'runtime') => {
    setBusyMode(kind);
    setProgress(0);
    setProgressText(kind === 'runtime' ? 'Downloading speech engine (~26 MB)...' : 'Checking disk space & connecting...');
    setErr(null);
    try {
      if (kind === 'runtime') await installSttRuntime();
      else await downloadSttModel('parakeet-tdt-0.6b-v3');
      setStt(await getSttStatus());
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      if (!msg.toLowerCase().includes('cancel')) setErr(msg);
    } finally {
      setBusyMode(null);
      setProgress(0);
      setProgressText('');
    }
  };

  if (stt.activeEngine !== 'unavailable') {
    const label =
      stt.activeEngine === 'whisper_large_v3_turbo'
        ? 'Whisper speech recognition'
        : stt.activeEngine === 'moonshine_base_en'
          ? 'Moonshine speech recognition'
          : 'Parakeet speech recognition';
    return (
      <div
        style={{
          display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '12px',
          padding: '12px 18px', borderRadius: 'var(--radius-lg)', background: 'var(--color-surface)',
          border: '1px solid var(--color-hairline)', boxShadow: 'var(--shadow-raised)', flexWrap: 'wrap',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '10px' }}>
          <Mic size={15} color="var(--color-success)" />
          <span style={{ fontSize: 'var(--text-sm)', fontWeight: 500, color: 'var(--color-text)' }}>{label}</span>
        </div>
        <Chip variant="success"><CheckCircle2 size={12} /> Ready offline</Chip>
      </div>
    );
  }

  const needsRuntimeOnly = (stt.parakeetWeightsInstalled || stt.moonshineWeightsInstalled) && !stt.parakeetBinaryFound;

  return (
    <div
      style={{
        display: 'flex', flexDirection: 'column', gap: '12px', padding: '18px 22px',
        borderRadius: 'var(--radius-lg)', background: 'var(--color-surface)',
        border: '1px solid var(--color-hairline)', boxShadow: 'var(--shadow-raised)',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '14px', flexWrap: 'wrap' }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: '4px', flex: '1 1 300px' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap' }}>
            <span style={{ fontSize: 'var(--text-base)', fontWeight: 500, color: 'var(--color-text)' }}>Speech transcription</span>
            <Chip variant="warning">Setup required</Chip>
          </div>
          {!busyMode ? (
            <p style={{ margin: 0, fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', lineHeight: 1.5 }}>
              {needsRuntimeOnly
                ? 'Model weights found. Install the 26 MB speech runtime to transcribe calls locally.'
                : 'Download Parakeet (640 MB) + speech runtime, or pick Moonshine in Settings.'}
            </p>
          ) : (
            <div style={{ marginTop: '6px', maxWidth: '300px' }}>
              <Progress value={progress} max={100} height={4} />
              <div className="tabular" style={{ fontSize: '11px', color: 'var(--color-secondary)', marginTop: '4px' }}>
                {progressText || `Downloading ${progress.toFixed(0)}%`}
              </div>
            </div>
          )}
        </div>
        {busyMode === 'parakeet' ? (
          <Button variant="secondary" size="sm" onClick={() => void cancelDownload('parakeet-tdt-0.6b-v3')}>Cancel</Button>
        ) : (
          <Button
            variant="primary"
            size="sm"
            disabled={Boolean(busyMode)}
            leftIcon={<Download size={13} />}
            onClick={() => void handleInstall(needsRuntimeOnly ? 'runtime' : 'parakeet')}
          >
            {needsRuntimeOnly ? 'Setup Speech Engine (26 MB)' : 'Download Parakeet'}
          </Button>
        )}
      </div>
      {err && <div style={{ fontSize: '11.5px', color: 'var(--color-danger)' }}>{err}</div>}
    </div>
  );
};
