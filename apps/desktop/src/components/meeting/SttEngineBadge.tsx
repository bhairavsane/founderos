import React, { useEffect, useState } from 'react';
import { CheckCircle2, Download, Mic } from 'lucide-react';
import { SttStatusPayload } from '../../types/meeting';
import { downloadSttModel, getSttStatus } from '../../services/meetingApi';
import { cancelDownload, listenToDownloadProgress } from '../../services/api';
import { Button } from '../ui/Button';
import { Chip } from '../ui/Chip';
import { Progress } from '../ui/Progress';

export const SttEngineBadge: React.FC = () => {
  const [stt, setStt] = useState<SttStatusPayload | null>(null);
  const [downloading, setDownloading] = useState(false);
  const [progress, setProgress] = useState(0);
  const [progressText, setProgressText] = useState('');
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    void getSttStatus().then(setStt);
  }, []);

  useEffect(() => {
    if (!downloading) return;
    let unlisten: (() => void) | null = null;
    void listenToDownloadProgress((p) => {
      if (!p.modelName.toLowerCase().includes('parakeet')) return;
      const pct = typeof p.percentage === 'number' && !isNaN(p.percentage) ? p.percentage : 0;
      const dlMb = ((p.downloadedBytes || 0) / (1024 * 1024)).toFixed(0);
      const totalMb = ((p.totalBytes || 0) / (1024 * 1024)).toFixed(0);
      const spd = typeof p.speedMbps === 'number' && p.speedMbps > 0 ? ` · ${p.speedMbps.toFixed(1)} MB/s` : '';
      setProgress(pct);
      setProgressText(`${dlMb} / ${totalMb} MB (${pct.toFixed(0)}%${spd})`);
    }).then((fn) => { unlisten = fn; });
    return () => { unlisten?.(); };
  }, [downloading]);

  if (!stt) return null;

  const isWeightsInstalled = stt.parakeetWeightsInstalled || stt.whisperWeightsInstalled;
  const isEngineReady = stt.activeEngine !== 'unavailable';

  const handleInstallParakeet = async () => {
    setDownloading(true);
    setProgress(0);
    setProgressText('Checking disk space & connecting...');
    setErr(null);
    try {
      await downloadSttModel('parakeet-tdt-0.6b-v3');
      setStt(await getSttStatus());
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      if (!msg.toLowerCase().includes('cancel')) setErr(msg);
    } finally {
      setDownloading(false);
      setProgress(0);
      setProgressText('');
    }
  };

  if (isWeightsInstalled) {
    return (
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: '12px',
          padding: '12px 18px',
          borderRadius: 'var(--radius-lg)',
          background: 'var(--color-surface)',
          border: '1px solid var(--color-hairline)',
          boxShadow: 'var(--shadow-raised)',
          flexWrap: 'wrap',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '10px' }}>
          <Mic size={15} color="var(--color-success)" />
          <span style={{ fontSize: 'var(--text-sm)', fontWeight: 500, color: 'var(--color-text)' }}>
            {stt.activeEngine === 'whisper_large_v3_turbo' ? 'Whisper speech recognition' : 'Parakeet speech recognition'}
          </span>
        </div>
        <Chip variant="success">
          <CheckCircle2 size={12} /> {isEngineReady ? 'Ready offline' : 'Installed'}
        </Chip>
      </div>
    );
  }

  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        gap: '12px',
        padding: '18px 22px',
        borderRadius: 'var(--radius-lg)',
        background: 'var(--color-surface)',
        border: '1px solid var(--color-hairline)',
        boxShadow: 'var(--shadow-raised)',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '14px', flexWrap: 'wrap' }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: '4px', flex: '1 1 300px' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap' }}>
            <span style={{ fontSize: 'var(--text-base)', fontWeight: 500, color: 'var(--color-text)' }}>
              Speech transcription
            </span>
            <Chip variant="warning">Setup required</Chip>
          </div>
          {!downloading ? (
            <p style={{ margin: 0, fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', lineHeight: 1.5 }}>
              Download Parakeet (640 MB, best for GPU &amp; Apple Silicon) or pick Moonshine for CPU in Settings.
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

        {downloading ? (
          <Button variant="secondary" size="sm" onClick={() => void cancelDownload('parakeet-tdt-0.6b-v3')}>
            Cancel
          </Button>
        ) : (
          <Button variant="primary" size="sm" leftIcon={<Download size={13} />} onClick={() => void handleInstallParakeet()}>
            Download Parakeet
          </Button>
        )}
      </div>

      {err && (
        <div role="alert" style={{ fontSize: 'var(--text-xs)', color: 'var(--color-danger)', background: 'var(--color-danger-subtle)', padding: '8px 12px', borderRadius: 'var(--radius-sm)' }}>
          {err}
        </div>
      )}
    </div>
  );
};
