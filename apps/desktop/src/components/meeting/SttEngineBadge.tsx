import React, { useEffect, useState } from 'react';
import { Download, Radio } from 'lucide-react';
import { SttStatusPayload } from '../../types/meeting';
import { downloadSttModel, getSttStatus, installSttRuntime } from '../../services/meetingApi';

export const SttEngineBadge: React.FC = () => {
  const [stt, setStt] = useState<SttStatusPayload | null>(null);
  const [busyLabel, setBusyLabel] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    void getSttStatus().then(setStt);
  }, []);

  if (!stt) return null;

  const label =
    stt.activeEngine === 'parakeet_tdt06b_v3'
      ? 'Parakeet-TDT 0.6B v3 (Default)'
      : stt.activeEngine === 'moonshine_base_en'
        ? 'Moonshine Base EN (Local)'
        : stt.activeEngine === 'whisper_large_v3_turbo'
          ? 'Whisper Large v3 Turbo (Fallback)'
          : 'Speech Engine Setup Needed';

  const handleInstall = async (kind: 'runtime' | 'parakeet') => {
    setBusyLabel(kind === 'runtime' ? 'Installing runtime (~26 MB)...' : 'Downloading Parakeet + runtime...');
    setErr(null);
    try {
      if (kind === 'runtime') await installSttRuntime();
      else await downloadSttModel('parakeet-tdt-0.6b-v3');
      const next = await getSttStatus();
      setStt(next);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyLabel(null);
    }
  };

  const hasSherpaWeights = stt.parakeetWeightsInstalled || stt.moonshineWeightsInstalled;
  const needsRuntimeOnly = hasSherpaWeights && !stt.parakeetBinaryFound;
  const needsParakeet = !hasSherpaWeights && stt.activeEngine === 'unavailable';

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

      {needsRuntimeOnly && (
        <button
          type="button"
          disabled={Boolean(busyLabel)}
          onClick={() => void handleInstall('runtime')}
          style={{
            display: 'inline-flex', alignItems: 'center', gap: '5px', padding: '4px 10px',
            borderRadius: '6px', border: '1px solid var(--color-hairline)', background: 'var(--color-panel)',
            color: 'var(--color-text)', fontSize: '11.5px', cursor: busyLabel ? 'wait' : 'pointer',
          }}
        >
          <Download size={12} /> {busyLabel ?? 'Setup Speech Engine (~26 MB)'}
        </button>
      )}
      {needsParakeet && (
        <button
          type="button"
          disabled={Boolean(busyLabel)}
          onClick={() => void handleInstall('parakeet')}
          style={{
            display: 'inline-flex', alignItems: 'center', gap: '5px', padding: '4px 10px',
            borderRadius: '6px', border: '1px solid var(--color-hairline)', background: 'var(--color-panel)',
            color: 'var(--color-text)', fontSize: '11.5px', cursor: busyLabel ? 'wait' : 'pointer',
          }}
        >
          <Download size={12} /> {busyLabel ?? 'Download Parakeet v3'}
        </button>
      )}
    </div>
  );
};
