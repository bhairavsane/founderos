import React, { useEffect, useState } from 'react';
import { Download, Radio } from 'lucide-react';
import { SttStatusPayload } from '../../types/meeting';
import { downloadSttModel, getSttStatus } from '../../services/meetingApi';

export const SttEngineBadge: React.FC = () => {
  const [stt, setStt] = useState<SttStatusPayload | null>(null);
  const [downloading, setDownloading] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    void getSttStatus().then(setStt);
  }, []);

  if (!stt) return null;

  const label =
    stt.activeEngine === 'parakeet_tdt06b_v3'
      ? 'Parakeet-TDT 0.6B v3 (Default)'
      : stt.activeEngine === 'whisper_large_v3_turbo'
        ? 'Whisper Large v3 Turbo (Fallback)'
        : 'Speech Engine Setup Needed';

  const handleInstallParakeet = async () => {
    setDownloading(true);
    setErr(null);
    try {
      await downloadSttModel('parakeet-tdt-0.6b-v3');
      const next = await getSttStatus();
      setStt(next);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setDownloading(false);
    }
  };

  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
        gap: '10px',
        padding: '9px 12px',
        borderRadius: 'var(--radius-sm)',
        background: 'var(--color-surface)',
        border: '1px solid var(--color-hairline)',
        fontSize: '12px',
        flexWrap: 'wrap',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
        <Radio size={13} color={stt.activeEngine === 'unavailable' ? 'var(--color-warning)' : 'var(--color-success)'} />
        <span style={{ fontWeight: 500, color: 'var(--color-text)' }}>{label}</span>
        {stt.reason && <span style={{ color: 'var(--color-secondary)' }}>· {stt.reason}</span>}
        {err && <span style={{ color: 'var(--color-danger)' }}>· {err}</span>}
      </div>

      {!stt.parakeetWeightsInstalled && (
        <button
          type="button"
          disabled={downloading}
          onClick={() => void handleInstallParakeet()}
          style={{
            display: 'inline-flex',
            alignItems: 'center',
            gap: '5px',
            padding: '4px 10px',
            borderRadius: '6px',
            border: '1px solid var(--color-hairline)',
            background: 'var(--color-panel)',
            color: 'var(--color-text)',
            fontSize: '11.5px',
            cursor: downloading ? 'wait' : 'pointer',
          }}
        >
          <Download size={12} /> {downloading ? 'Downloading Parakeet...' : 'Download Parakeet v3'}
        </button>
      )}
    </div>
  );
};
