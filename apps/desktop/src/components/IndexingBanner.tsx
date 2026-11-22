import React, { useState, useEffect } from 'react';
import { listen } from '@tauri-apps/api/event';
import { IndexingProgress } from '../types';
import { pauseIndexing, resumeIndexing, cancelIndexing } from '../services/api';

export const IndexingBanner: React.FC = () => {
  const [progress, setProgress] = useState<IndexingProgress | null>(null);
  const [showDrawer, setShowDrawer] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<IndexingProgress>('indexing-progress', (e) => {
      setProgress(e.payload);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  if (!progress || progress.state === 'completed' || progress.state === 'cancelled') {
    return null;
  }

  const pct = Math.min(
    100,
    Math.round(((progress.bytesDone || 0) / Math.max(progress.bytesTotal || 1, 1)) * 100)
  );

  const formatMb = (b?: number) => ((b || 0) / (1024 * 1024)).toFixed(1);

  return (
    <div style={{ background: '#111827', border: '1px solid #374151', borderRadius: '8px', padding: '16px', marginBottom: '20px' }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '10px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          <span style={{ fontSize: '11px', fontWeight: 700, textTransform: 'uppercase', background: '#1e3a8a', color: '#93c5fd', padding: '2px 8px', borderRadius: '4px' }}>
            {progress.stage}
          </span>
          <span style={{ fontSize: '13px', fontWeight: 600, color: '#f3f4f6' }}>
            {progress.currentFile ? progress.currentFile.name : 'Scanning files...'}
          </span>
          <span style={{ fontSize: '11px', color: '#9ca3af' }}>
            ({progress.modality || 'file'})
          </span>
        </div>
        <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
          {progress.state === 'paused' ? (
            <button
              onClick={() => resumeIndexing(progress.runId)}
              style={{ padding: '4px 10px', borderRadius: '4px', background: '#059669', color: '#fff', border: 'none', cursor: 'pointer', fontSize: '11px', fontWeight: 600 }}
            >
              Resume
            </button>
          ) : (
            <button
              onClick={() => pauseIndexing(progress.runId)}
              style={{ padding: '4px 10px', borderRadius: '4px', background: '#d97706', color: '#fff', border: 'none', cursor: 'pointer', fontSize: '11px', fontWeight: 600 }}
            >
              Pause
            </button>
          )}
          <button
            onClick={() => cancelIndexing(progress.runId)}
            style={{ padding: '4px 10px', borderRadius: '4px', background: '#dc2626', color: '#fff', border: 'none', cursor: 'pointer', fontSize: '11px', fontWeight: 600 }}
          >
            Cancel
          </button>
        </div>
      </div>

      <div style={{ width: '100%', height: '6px', background: '#1f2937', borderRadius: '3px', overflow: 'hidden', marginBottom: '8px' }}>
        <div
          style={{
            height: '100%',
            background: 'linear-gradient(90deg, #2563eb, #38bdf8)',
            width: `${pct}%`,
            transition: 'width 100ms ease-out',
          }}
        />
      </div>

      <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: '12px', color: '#9ca3af' }}>
        <span>
          {formatMb(progress.bytesDone)} / {formatMb(progress.bytesTotal)} MB ({pct}%)
          · Files: {progress.filesDone} / {progress.filesTotal || '?'}
          {progress.skipped > 0 && <span style={{ color: '#fbbf24', marginLeft: '6px' }}>· Skipped: {progress.skipped}</span>}
          {progress.failed > 0 && <span style={{ color: '#f87171', marginLeft: '6px' }}>· Failed: {progress.failed}</span>}
        </span>
        {progress.issues && progress.issues.length > 0 && (
          <button
            onClick={() => setShowDrawer(!showDrawer)}
            style={{ background: 'transparent', border: 'none', color: '#60a5fa', cursor: 'pointer', fontSize: '11px', textDecoration: 'underline' }}
          >
            {showDrawer ? 'Hide Issues' : `View Issues (${progress.issues.length})`}
          </button>
        )}
      </div>

      {showDrawer && progress.issues && (
        <div style={{ marginTop: '12px', maxHeight: '140px', overflowY: 'auto', background: '#030712', borderRadius: '4px', padding: '8px 12px', border: '1px solid #1f2937' }}>
          {progress.issues.map((iss, i) => (
            <div key={i} style={{ fontSize: '11px', color: '#9ca3af', marginBottom: '4px', display: 'flex', justifyContent: 'space-between' }}>
              <span style={{ color: '#e5e7eb', fontWeight: 500 }}>{iss.fileName}</span>
              <span style={{ color: '#f87171' }}>{iss.reason}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
