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
      ? 'Parakeet Speech Engine (Ready)'
      : stt.activeEngine === 'whisper_large_v3_turbo'
        ? 'Whisper Speech Engine (Ready)'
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
        padding: '10px 16px',
        borderRadius: 'var(--radius-full)',
        background: 'var(--color-surface)',
        border: '1px solid var(--color-hairline)',
        boxShadow: '0 2px 8px rgba(17, 19, 23, 0.03)',
        fontSize: '12px',
        flexWrap: 'wrap',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
        <Radio size={13} color={stt.activeEngine === 'unavailable' ? 'var(--color-warning)' : '#38B29A'} />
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
            padding: '5px 12px',
            borderRadius: 'var(--radius-full)',
            border: 'none',
            background: '#111317',
            color: '#FFFFFF',
            fontSize: '11.5px',
            fontWeight: 500,
            cursor: downloading ? 'wait' : 'pointer',
          }}
        >
          <Download size={12} /> {downloading ? 'Downloading...' : 'Download speech model'}
        </button>
      )}
    </div>
  );
};
